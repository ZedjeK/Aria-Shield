//! Un dossier réservé aux administrateurs : le seul endroit d'où une appli qui tourne élevée peut être lancée
//! (décision 0017). Ce module juge les droits ; il ne les pose pas et ne corrige rien.
//!
//! Ne rien pouvoir écrire dans le dossier ne suffit pas : qui peut supprimer un enfant d'un dossier parent peut
//! renommer le dossier et en recréer un autre au même chemin. La chaîne entière, jusqu'à la racine du disque, est
//! donc jugée.
//!
//! Les règles se testent partout ; la lecture des droits ([`windows`]) seulement sous Windows.

/// Droits qui permettent de changer ce que contient un dossier, ou ses fichiers : écrire, ajouter, supprimer,
/// changer les attributs, les droits ou le propriétaire, et les droits génériques qui les donnent.
const ECRITURE: u32 = 0x0000_0002 // FILE_WRITE_DATA
    | 0x0000_0004 // FILE_APPEND_DATA
    | 0x0000_0010 // FILE_WRITE_EA
    | 0x0000_0040 // FILE_DELETE_CHILD
    | 0x0000_0100 // FILE_WRITE_ATTRIBUTES
    | 0x0001_0000 // DELETE
    | 0x0004_0000 // WRITE_DAC
    | 0x0008_0000 // WRITE_OWNER
    | 0x1000_0000 // GENERIC_ALL
    | 0x4000_0000; // GENERIC_WRITE

/// Sur un dossier parent, seuls comptent les droits qui permettent de déplacer ce qu'il contient ou de reprendre le
/// parent lui-même. Créer un dossier à côté (permis à tous à la racine d'un disque) ne remplace rien.
const REMPLACEMENT: u32 = 0x0000_0040 // FILE_DELETE_CHILD
    | 0x0001_0000 // DELETE
    | 0x0004_0000 // WRITE_DAC
    | 0x0008_0000 // WRITE_OWNER
    | 0x1000_0000; // GENERIC_ALL

/// La racine du disque ne se supprime ni ne se renomme : `DELETE` n'y donne rien, et certains Windows l'accordent à
/// tous les comptes connectés. Les autres droits de [`REMPLACEMENT`] y gardent leur effet.
const REMPLACEMENT_A_LA_RACINE: u32 = REMPLACEMENT & !0x0001_0000;

/// « CREATEUR PROPRIETAIRE » : ne vaut que pour celui qui crée un fichier, donc qui avait déjà le droit d'en créer.
const CREATEUR: &str = "S-1-3-0";

/// Une règle d'accès qui autorise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regle {
    /// Le SID visé, sous sa forme texte (`S-1-5-…`).
    pub qui: String,
    /// Le masque des droits accordés.
    pub droits: u32,
    /// La règle ne vaut que pour ce que le dossier contient, pas pour le dossier lui-même.
    pub heritee_seulement: bool,
}

/// Les droits d'un dossier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Droits {
    /// Le SID du propriétaire, qui peut toujours changer les droits.
    pub proprietaire: String,
    /// Les règles qui autorisent ; rien si le dossier n'a pas de liste de droits, ce qui laisse tout à tous.
    pub regles: Option<Vec<Regle>>,
}

/// Système, administrateurs, TrustedInstaller et autres comptes de service : ceux à qui Windows réserve déjà
/// `Program Files`.
fn de_confiance(sid: &str) -> bool {
    sid == "S-1-5-18" || sid == "S-1-5-32-544" || sid.starts_with("S-1-5-80-")
}

/// Pourquoi ce dossier n'est pas réservé, lui seul (`masque` : [`ECRITURE`] pour le dossier de l'appli,
/// [`REMPLACEMENT`] pour un parent, [`REMPLACEMENT_A_LA_RACINE`] pour la racine du disque).
fn refus(droits: &Droits, masque: u32, parent: bool) -> Option<String> {
    if !de_confiance(&droits.proprietaire) {
        return Some(format!(
            "son propriétaire ({}) peut en changer les droits",
            droits.proprietaire
        ));
    }
    let Some(regles) = &droits.regles else {
        return Some("il n'a aucune liste de droits : tout le monde peut y écrire".to_owned());
    };
    regles
        .iter()
        // Sur un parent, une règle pour son contenu se lit sur le contenu lui-même, jugé à son tour.
        .filter(|r| !(parent && r.heritee_seulement))
        .find(|r| r.qui != CREATEUR && !de_confiance(&r.qui) && r.droits & masque != 0)
        .map(|r| {
            if parent {
                format!("{} peut le renommer ou le remplacer", r.qui)
            } else {
                format!("{} peut y écrire", r.qui)
            }
        })
}

/// Pourquoi le premier dossier de la chaîne n'est pas réservé aux administrateurs ; rien s'il l'est. `chaine` va du
/// dossier jugé à la racine du disque.
pub fn juger<'a>(chaine: impl IntoIterator<Item = (&'a str, &'a Droits)>) -> Option<String> {
    let mut chaine = chaine.into_iter().enumerate().peekable();
    while let Some((rang, (nom, droits))) = chaine.next() {
        let parent = rang > 0;
        // Le dernier maillon est la racine du disque.
        let masque = match (parent, chaine.peek()) {
            (false, _) => ECRITURE,
            (true, Some(_)) => REMPLACEMENT,
            (true, None) => REMPLACEMENT_A_LA_RACINE,
        };
        if let Some(raison) = refus(droits, masque, parent) {
            return Some(format!("« {nom} » : {raison}"));
        }
    }
    None
}

/// La lecture des droits, par l'API de Windows.
#[cfg(windows)]
pub mod windows {
    use std::io;
    use std::path::{Component, Path, Prefix};

    use ::windows::Win32::Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree};
    use ::windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, GetNamedSecurityInfoW, SE_FILE_OBJECT,
    };
    use ::windows::Win32::Security::{
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, GetAce, INHERIT_ONLY_ACE,
        OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    };
    use ::windows::Win32::System::Com::CoTaskMemFree;
    use ::windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};
    use ::windows::Win32::System::SystemServices::PROCESS_MITIGATION_REDIRECTION_TRUST_POLICY;
    use ::windows::Win32::System::Threading::{ProcessRedirectionTrustPolicy, SetProcessMitigationPolicy};
    use ::windows::Win32::UI::Shell::{FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    use ::windows::core::{HSTRING, PWSTR};

    use super::{Droits, Regle, juger};

    /// Le type de règle qui autorise, et ceux qui refusent (simple, à objet, à condition). Tout autre type est traité
    /// comme une autorisation sans limite : ce module ne sait pas le lire, et le doute refuse.
    const AUTORISE: u8 = 0;
    const REFUSE: [u8; 4] = [1, 6, 10, 12];

    /// Le processus ne suit plus les jonctions créées sans les droits administrateur. Une appli élevée écrit dans son
    /// dossier de données, dans le profil : un programme sans droits pourrait y poser une jonction pour détourner ces
    /// écritures, ou un effacement, vers un dossier de Windows. Sans retour, pour toute la vie du processus.
    ///
    /// # Errors
    /// Un Windows qui n'a pas cette protection.
    #[allow(unsafe_code)]
    pub fn refuser_les_redirections() -> io::Result<()> {
        let mut regle = PROCESS_MITIGATION_REDIRECTION_TRUST_POLICY::default();
        // Le premier bit : « EnforceRedirectionTrust ».
        regle.Anonymous.Flags = 1;
        // SAFETY : la structure vit pendant l'appel, qui la lit sur la taille donnée.
        unsafe {
            SetProcessMitigationPolicy(
                ProcessRedirectionTrustPolicy,
                std::ptr::from_ref(&regle).cast(),
                std::mem::size_of_val(&regle),
            )
        }
        .map_err(io::Error::other)
    }

    /// Les bibliothèques que le processus charge ensuite par leur seul nom viennent de System32, jamais du dossier de
    /// l'exe : lancée depuis un zip décompressé, une appli élevée n'y prend pas un fichier posé par un programme sans
    /// droits. Celles que Windows charge avant `main` relèvent de l'éditeur de liens (`build.rs` du squelette). Sans
    /// retour, pour toute la vie du processus.
    ///
    /// # Errors
    /// Windows refuse le réglage.
    #[allow(unsafe_code)]
    pub fn charger_depuis_windows() -> io::Result<()> {
        // SAFETY : l'appel ne reçoit qu'une constante, et ne règle que le chargement des bibliothèques à venir.
        unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }.map_err(io::Error::other)
    }

    /// `Program Files`, demandé à Windows : une variable d'environnement peut être changée sans droits.
    ///
    /// # Errors
    /// Windows ne connaît pas ce dossier.
    #[allow(unsafe_code)]
    pub fn programmes() -> io::Result<std::path::PathBuf> {
        // SAFETY : l'identifiant est une constante ; Windows alloue le chemin, libéré juste après sa copie.
        let chemin = unsafe { SHGetKnownFolderPath(&FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, None) }
            .map_err(io::Error::other)?;
        // SAFETY : Windows vient d'écrire une chaîne UTF-16 terminée par un zéro.
        let texte = unsafe { chemin.to_string() }.map_err(io::Error::other);
        // SAFETY : le bloc vient de SHGetKnownFolderPath et n'est libéré qu'ici.
        unsafe { CoTaskMemFree(Some(chemin.0.cast())) };
        texte.map(std::path::PathBuf::from)
    }

    /// Pourquoi `chemin` (un dossier ou un fichier), ou l'un de ses parents, n'est pas réservé aux administrateurs ;
    /// rien s'il l'est. À demander pour le dossier de l'appli et pour chaque fichier lancé ou chargé : un fichier
    /// déplacé dans un dossier réservé garde ses propres droits.
    ///
    /// # Errors
    /// Un dossier qui n'existe pas, ou des droits illisibles : à traiter comme un refus.
    pub fn pourquoi_non_reserve(chemin: &Path) -> io::Result<Option<String>> {
        let complet = std::path::absolute(chemin)?;
        // Les droits d'un partage se changent depuis la machine qui le sert : elle n'est pas jugeable d'ici.
        if matches!(
            complet.components().next(),
            Some(Component::Prefix(p)) if !matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        ) {
            return Ok(Some(format!(
                "« {} » n'est pas sur un disque de ce PC",
                complet.display()
            )));
        }
        // La racine d'un lecteur virtuel (`subst`) ou d'un lecteur réseau mène ailleurs : ses vrais parents ne
        // seraient pas jugés. Seule la racine se compare au chemin réel, pour qu'un nom court (`PROGRA~1`) passe.
        let racine = complet.ancestors().last().unwrap_or(&complet);
        if !meme_chemin(racine, &std::fs::canonicalize(racine)?) {
            return Ok(Some(format!(
                "« {} » est un lecteur virtuel ou réseau",
                racine.display()
            )));
        }
        let mut chaine = Vec::new();
        for ancetre in complet.ancestors() {
            // Un lien ou une jonction mène ailleurs que ce que dit le chemin.
            if ancetre.symlink_metadata()?.file_type().is_symlink() {
                return Ok(Some(format!("« {} » est un lien", ancetre.display())));
            }
            chaine.push((ancetre.display().to_string(), lire(ancetre)?));
        }
        Ok(juger(chaine.iter().map(|(nom, droits)| (nom.as_str(), droits))))
    }

    /// Le même chemin, à la casse près et sans le préfixe que Windows ajoute au chemin réel.
    fn meme_chemin(demande: &Path, reel: &Path) -> bool {
        let net = |p: &Path| {
            let texte = p.to_string_lossy().to_lowercase();
            texte
                .strip_prefix(r"\\?\")
                .unwrap_or(&texte)
                .trim_end_matches('\\')
                .to_owned()
        };
        net(demande) == net(reel)
    }

    /// Libère à la sortie le bloc alloué par Windows.
    struct Bloc(*mut core::ffi::c_void);

    impl Drop for Bloc {
        #[allow(unsafe_code)]
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY : le bloc vient de Windows (LocalAlloc) et n'est libéré qu'ici.
                unsafe { LocalFree(Some(HLOCAL(self.0))) };
            }
        }
    }

    #[allow(unsafe_code)]
    fn texte_du_sid(sid: PSID) -> io::Result<String> {
        let mut texte = PWSTR::null();
        // SAFETY : `sid` pointe dans un descripteur encore alloué ; Windows alloue le texte, libéré par `Bloc`.
        unsafe { ConvertSidToStringSidW(sid, &raw mut texte) }.map_err(io::Error::other)?;
        let _bloc = Bloc(texte.0.cast());
        // SAFETY : Windows vient d'écrire une chaîne UTF-16 terminée par un zéro.
        unsafe { texte.to_string() }.map_err(io::Error::other)
    }

    #[allow(unsafe_code)]
    fn lire(chemin: &Path) -> io::Result<Droits> {
        let nom = HSTRING::from(chemin.as_os_str());
        let mut proprietaire = PSID::default();
        let mut liste: *mut ACL = std::ptr::null_mut();
        let mut descripteur = PSECURITY_DESCRIPTOR::default();
        // SAFETY : les trois sorties sont des variables locales ; le descripteur alloué est libéré par `Bloc`, et
        // `proprietaire` comme `liste` pointent dedans.
        let code = unsafe {
            GetNamedSecurityInfoW(
                &nom,
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                Some(&raw mut proprietaire),
                None,
                Some(&raw mut liste),
                None,
                &raw mut descripteur,
            )
        };
        if code != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(
                i32::try_from(code.0).unwrap_or(i32::MAX),
            ));
        }
        let _bloc = Bloc(descripteur.0);
        let proprietaire = texte_du_sid(proprietaire)?;
        if liste.is_null() {
            return Ok(Droits {
                proprietaire,
                regles: None,
            });
        }
        // SAFETY : `liste` n'est pas nul et pointe dans le descripteur, encore alloué.
        let nombre = u32::from(unsafe { (*liste).AceCount });
        let mut regles = Vec::new();
        for rang in 0..nombre {
            let mut entree = std::ptr::null_mut();
            // SAFETY : `rang` est inférieur au nombre de règles de la liste.
            unsafe { GetAce(liste, rang, &raw mut entree) }.map_err(io::Error::other)?;
            // SAFETY : toute règle commence par cet en-tête.
            let entete = unsafe { *entree.cast::<ACE_HEADER>() };
            let heritee_seulement = u32::from(entete.AceFlags) & INHERIT_ONLY_ACE.0 != 0;
            if REFUSE.contains(&entete.AceType) {
                continue;
            }
            if entete.AceType != AUTORISE {
                regles.push(Regle {
                    qui: "une règle d'un type non reconnu".to_owned(),
                    droits: u32::MAX,
                    heritee_seulement,
                });
            } else {
                let regle = entree.cast::<ACCESS_ALLOWED_ACE>();
                // SAFETY : une règle de ce type a un masque, puis le SID à partir de `SidStart`.
                let (droits, sid) = unsafe { ((*regle).Mask, PSID((&raw mut (*regle).SidStart).cast())) };
                regles.push(Regle {
                    qui: texte_du_sid(sid)?,
                    droits,
                    heritee_seulement,
                });
            }
        }
        Ok(Droits {
            proprietaire,
            regles: Some(regles),
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn le_dossier_de_windows_est_reserve() {
            let windows = std::env::var_os("SystemRoot").unwrap();
            assert_eq!(pourquoi_non_reserve(Path::new(&windows)).unwrap(), None);
        }

        /// Essai à lancer seul et sans droits administrateur (la protection vaut pour tout le processus, et une
        /// jonction créée en administrateur reste suivie) :
        /// `cargo test --all-features une_jonction_posee_sans_droits -- --ignored`.
        #[test]
        #[ignore = "pose une protection sur tout le processus ; à lancer seul, sans droits administrateur"]
        fn une_jonction_posee_sans_droits_n_est_plus_suivie() {
            let temp = tempfile::tempdir().unwrap();
            let (cible, jonction) = (temp.path().join("cible"), temp.path().join("jonction"));
            std::fs::create_dir(&cible).unwrap();
            std::fs::write(cible.join("temoin"), b"1").unwrap();
            let pose = std::process::Command::new("cmd")
                .args(["/d", "/c", "mklink", "/J"])
                .arg(&jonction)
                .arg(&cible)
                .status()
                .unwrap();
            assert!(pose.success());
            assert!(std::fs::read(jonction.join("temoin")).is_ok(), "avant : suivie");
            refuser_les_redirections().unwrap();
            let apres = std::fs::read(jonction.join("temoin"));
            assert!(apres.is_err(), "après : refusée, lu {apres:?}");
            assert!(std::fs::write(jonction.join("detourne"), b"2").is_err());
            assert!(!cible.join("detourne").exists());
        }

        #[test]
        fn program_files_est_reserve() {
            let programmes = programmes().unwrap();
            assert_eq!(pourquoi_non_reserve(Path::new(&programmes)).unwrap(), None);
        }

        #[test]
        fn un_fichier_de_windows_est_reserve_pas_un_fichier_du_profil() {
            let windows = std::env::var_os("SystemRoot").unwrap();
            let bibliotheque = Path::new(&windows).join("System32").join("kernel32.dll");
            assert_eq!(pourquoi_non_reserve(&bibliotheque).unwrap(), None);
            let temp = tempfile::tempdir().unwrap();
            let fichier = temp.path().join("appli.exe");
            std::fs::write(&fichier, "").unwrap();
            assert!(pourquoi_non_reserve(&fichier).unwrap().is_some());
        }

        #[test]
        fn un_dossier_du_profil_ne_l_est_pas() {
            let temp = tempfile::tempdir().unwrap();
            assert!(pourquoi_non_reserve(temp.path()).unwrap().is_some());
        }

        /// L'essai de la décision 0017 : fermer le dossier lui-même ne suffit pas, son parent permet de le renommer.
        #[test]
        fn un_dossier_ferme_dans_le_profil_reste_refuse() {
            let temp = tempfile::tempdir().unwrap();
            let ferme = temp.path().join("ferme");
            std::fs::create_dir(&ferme).unwrap();
            let sortie = std::process::Command::new("icacls")
                .arg(&ferme)
                .args([
                    "/inheritance:r",
                    "/grant:r",
                    "*S-1-5-18:(OI)(CI)F",
                    "*S-1-5-32-544:(OI)(CI)F",
                ])
                .output()
                .unwrap();
            assert!(sortie.status.success(), "{sortie:?}");
            let raison = pourquoi_non_reserve(&ferme);
            // Sans droits administrateur, ses droits ne sont plus lisibles par ce test : c'est aussi un refus.
            assert!(!matches!(raison, Ok(None)), "{raison:?}");
            // Rend la main au nettoyage du dossier temporaire.
            let _ = std::process::Command::new("icacls")
                .arg(&ferme)
                .arg("/reset")
                .output();
        }

        #[test]
        fn une_jonction_vers_un_dossier_reserve_est_refusee() {
            let temp = tempfile::tempdir().unwrap();
            let lien = temp.path().join("lien");
            let windows = std::env::var_os("SystemRoot").unwrap();
            let sortie = std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .arg(&lien)
                .arg(&windows)
                .output()
                .unwrap();
            assert!(sortie.status.success(), "{sortie:?}");
            let raison = pourquoi_non_reserve(&lien).unwrap().unwrap();
            assert!(raison.contains("lien"), "{raison}");
            // Retire la jonction seule, jamais sa cible.
            std::fs::remove_dir(&lien).unwrap();
        }

        /// Retire le lecteur virtuel même si le test échoue.
        struct Lecteur(String);

        impl Drop for Lecteur {
            fn drop(&mut self) {
                let _ = std::process::Command::new("subst").args([&self.0, "/d"]).output();
            }
        }

        #[test]
        fn un_lecteur_virtuel_est_refuse() {
            let temp = tempfile::tempdir().unwrap();
            let lettre = ('Q'..='Z')
                .map(|l| format!("{l}:"))
                .find(|l| !Path::new(&format!("{l}{}", std::path::MAIN_SEPARATOR)).exists())
                .unwrap();
            let sortie = std::process::Command::new("subst")
                .arg(&lettre)
                .arg(temp.path())
                .output()
                .unwrap();
            assert!(sortie.status.success(), "{sortie:?}");
            let lecteur = Lecteur(lettre);
            let racine = format!("{}{}", lecteur.0, std::path::MAIN_SEPARATOR);
            let raison = pourquoi_non_reserve(Path::new(&racine)).unwrap().unwrap();
            assert!(raison.contains("virtuel"), "{raison}");
        }

        #[test]
        fn un_chemin_reseau_est_refuse() {
            let raison = pourquoi_non_reserve(Path::new(r"\\serveur\partage\Aria-Essai")).unwrap();
            assert!(raison.unwrap().contains("disque"));
        }

        #[test]
        fn un_dossier_absent_est_une_erreur() {
            let temp = tempfile::tempdir().unwrap();
            assert!(pourquoi_non_reserve(&temp.path().join("absent")).is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADMINS: &str = "S-1-5-32-544";
    const SYSTEME: &str = "S-1-5-18";
    const INSTALLEUR: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";
    const UTILISATEURS: &str = "S-1-5-32-545";
    const LECTURE: u32 = 0x0012_00A9;
    const TOUT: u32 = 0x001F_01FF;

    fn regle(qui: &str, droits: u32) -> Regle {
        Regle {
            qui: qui.to_owned(),
            droits,
            heritee_seulement: false,
        }
    }

    fn droits(proprietaire: &str, regles: Vec<Regle>) -> Droits {
        Droits {
            proprietaire: proprietaire.to_owned(),
            regles: Some(regles),
        }
    }

    fn reserve() -> Droits {
        droits(
            INSTALLEUR,
            vec![
                regle(SYSTEME, TOUT),
                regle(ADMINS, TOUT),
                regle(UTILISATEURS, LECTURE),
            ],
        )
    }

    fn juger_un(d: &Droits) -> Option<String> {
        juger([("appli", d)])
    }

    #[test]
    fn une_chaine_reservee_passe() {
        let (a, b) = (reserve(), reserve());
        assert_eq!(juger([("appli", &a), ("racine", &b)]), None);
    }

    #[test]
    fn un_proprietaire_ordinaire_est_refuse() {
        let d = droits("S-1-5-21-1-2-3-1001", vec![regle(ADMINS, TOUT)]);
        assert!(juger_un(&d).unwrap().contains("propriétaire"));
    }

    #[test]
    fn un_droit_d_ecriture_pour_un_autre_est_refuse() {
        for droit in [
            0x2,
            0x4,
            0x40,
            0x1_0000,
            0x4_0000,
            0x8_0000,
            0x1000_0000,
            0x4000_0000,
        ] {
            let d = droits(ADMINS, vec![regle(UTILISATEURS, droit)]);
            assert!(juger_un(&d).is_some(), "droit {droit:#x}");
        }
    }

    #[test]
    fn la_lecture_et_le_createur_ne_comptent_pas() {
        let d = droits(
            ADMINS,
            vec![
                regle(UTILISATEURS, LECTURE),
                regle(UTILISATEURS, 0x8000_0000 | 0x2000_0000),
                regle(CREATEUR, TOUT),
            ],
        );
        assert_eq!(juger_un(&d), None);
    }

    #[test]
    fn une_regle_pour_le_contenu_compte_sur_le_dossier_juge_pas_sur_ses_parents() {
        let mut herite = regle(UTILISATEURS, TOUT);
        herite.heritee_seulement = true;
        let (ouvert, sain) = (droits(ADMINS, vec![herite]), reserve());
        assert!(juger([("appli", &ouvert)]).is_some());
        assert_eq!(juger([("appli", &sain), ("racine", &ouvert)]), None);
    }

    #[test]
    fn un_parent_qui_laisse_renommer_est_refuse() {
        let sain = reserve();
        let parent = droits(ADMINS, vec![regle("S-1-5-21-1-2-3-1001", 0x40)]);
        let raison = juger([("appli", &sain), ("profil", &parent)]).unwrap();
        assert!(
            raison.contains("profil") && raison.contains("renommer"),
            "{raison}"
        );
    }

    #[test]
    fn creer_a_cote_dans_un_parent_ne_remplace_rien() {
        let sain = reserve();
        let racine = droits(INSTALLEUR, vec![regle("S-1-5-11", 0x4)]);
        assert_eq!(juger([("appli", &sain), ("racine", &racine)]), None);
    }

    /// « Modification » pour les comptes connectés, vue à la racine du disque de certains Windows (0x1301bf : avec
    /// `DELETE`, sans `FILE_DELETE_CHILD`).
    #[test]
    fn supprimer_la_racine_du_disque_ne_remplace_rien() {
        let sain = reserve();
        let racine = droits(INSTALLEUR, vec![regle("S-1-5-11", 0x0013_01BF)]);
        assert_eq!(juger([("appli", &sain), ("racine", &racine)]), None);
        // Le même droit sur un parent qui n'est pas la racine permet de le renommer : il reste refusé.
        assert!(juger([("appli", &sain), ("parent", &racine), ("racine", &sain)]).is_some());
        // Et sur le dossier de l'appli, même à la racine du disque.
        assert!(juger([("appli", &racine)]).is_some());
    }

    #[test]
    fn les_autres_droits_de_remplacement_restent_refuses_sur_la_racine() {
        let sain = reserve();
        for droit in [0x40, 0x4_0000, 0x8_0000, 0x1000_0000] {
            let racine = droits(INSTALLEUR, vec![regle("S-1-5-11", droit)]);
            assert!(
                juger([("appli", &sain), ("racine", &racine)]).is_some(),
                "droit {droit:#x}"
            );
        }
    }

    #[test]
    fn sans_liste_de_droits_tout_est_ouvert() {
        let d = Droits {
            proprietaire: ADMINS.to_owned(),
            regles: None,
        };
        assert!(juger_un(&d).is_some());
    }
}
