//! « Démarrer avec Windows » : une valeur au nom de l'exe dans `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`,
//! qui lance l'exe avec [`ARGUMENT_SILENCIEUX`]. Désactivé par défaut, sans droits administrateur. L'état est toujours
//! relu dans le registre, jamais retenu : l'utilisateur peut le changer ailleurs, notamment dans la page
//! « Applications de démarrage » de Windows (`StartupApproved`).
//!
//! L'entrée compte seulement si elle lance l'exe en cours : le nom de la valeur ne distingue pas les majuscules, et
//! une copie lancée avant l'installation, ou l'ancienne version d'une refonte (`aria-vault` pour `Aria-Vault`), a pu
//! l'écrire avec un autre chemin. L'exe installé la reprend à son lancement ([`windows::suivre`]).
//!
//! Les règles se testent partout ; l'accès au registre ([`windows`]) seulement sous Windows.

use std::path::{Path, PathBuf};

use crate::{identite, installation};

/// Argument du lancement à l'ouverture de session : l'icône seule, la fenêtre reste rangée.
pub const ARGUMENT_SILENCIEUX: &str = "--silencieux";

/// La clé des programmes lancés à l'ouverture de session.
pub const CLE_RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// La clé où Windows note qu'une entrée a été désactivée dans « Applications de démarrage ».
pub const CLE_APPROUVES: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

/// Le nom de la valeur dans le registre : celui de l'exe.
pub fn nom_valeur() -> &'static str {
    identite::nom_exe()
}

/// La ligne de commande enregistrée : l'exe entre guillemets, puis l'argument silencieux.
pub fn commande_pour(exe: &Path) -> String {
    format!("\"{}\" {ARGUMENT_SILENCIEUX}", exe.display())
}

/// L'appli démarrera-t-elle avec Windows ?
///
/// `run` : la commande lue sous [`CLE_RUN`] ; `approuve` : les octets lus sous [`CLE_APPROUVES`]. Premier octet
/// pair, ou pas de valeur (jamais touchée) : activée ; impair : désactivée dans Windows.
pub fn est_actif(run: Option<&str>, approuve: Option<&[u8]>) -> bool {
    let inscrit = run.is_some_and(|commande| !commande.trim().is_empty());
    let autorise = approuve
        .and_then(<[u8]>::first)
        .is_none_or(|octet| octet % 2 == 0);
    inscrit && autorise
}

/// L'exe que lance une commande de `Run` : le chemin entre guillemets, ou, sans guillemets, tout jusqu'au premier
/// « .exe ». Rien si la commande n'en nomme pas.
pub fn exe_de(commande: &str) -> Option<PathBuf> {
    let commande = commande.trim();
    let chemin = match commande.strip_prefix('"') {
        Some(reste) => reste.get(..reste.find('"')?)?,
        None => commande.get(..commande.to_ascii_lowercase().find(".exe")? + ".exe".len())?,
    };
    (!chemin.trim().is_empty()).then(|| PathBuf::from(chemin))
}

/// La commande lance-t-elle cet exe ? Sans tenir compte de la casse, comme Windows.
pub fn lance(commande: &str, exe: &Path) -> bool {
    exe_de(commande)
        .is_some_and(|vise| installation::chemin_comparable(&vise) == installation::chemin_comparable(exe))
}

/// Le lancement a-t-il demandé le mode silencieux (icône seule, fenêtre rangée) ?
pub fn est_silencieux<I, S>(arguments: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    arguments
        .into_iter()
        .any(|a| a.as_ref().eq_ignore_ascii_case(ARGUMENT_SILENCIEUX))
}

/// L'argument qui demande à l'appli déjà ouverte de se fermer : `Aria-Nom.exe --quitter`.
pub const ARGUMENT_QUITTER: &str = "--quitter";

/// Le lancement demande-t-il de fermer l'appli déjà ouverte ? L'instance unique transmet la demande à celle qui
/// tourne, qui se ferme comme par « Quitter » ; sans appli ouverte, ce lancement s'arrête sans fenêtre. Pour un
/// script, une installation ou un essai, qui n'ont pas d'autre moyen propre de l'arrêter.
pub fn quitter_demande<I, S>(arguments: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    arguments
        .into_iter()
        .any(|a| a.as_ref().eq_ignore_ascii_case(ARGUMENT_QUITTER))
}

/// Le démarrage d'une appli élevée en permanence (décision 0017) : une tâche planifiée aux privilèges les plus
/// élevés, lancée à l'ouverture de session de l'utilisateur. Une entrée de `Run` ne le peut pas : Windows ne lance pas
/// ainsi un exe qui demande les droits. L'état est relu du planificateur à chaque fois.
#[cfg(feature = "droits")]
pub mod tache {
    use std::path::Path;

    use crate::installation;

    /// La description XML de la tâche : `exe`, avec `arguments`, à l'ouverture de session de `utilisateur` (son SID),
    /// avec les droits les plus élevés, sur batterie comme sur secteur et sans limite de durée.
    pub fn xml(exe: &Path, utilisateur: &str, arguments: &str) -> String {
        let arguments = echapper(arguments);
        let commande = echapper(&exe.display().to_string());
        let dossier = echapper(&exe.parent().map_or_else(String::new, |d| d.display().to_string()));
        let utilisateur = echapper(utilisateur);
        format!(
            r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers>
    <LogonTrigger>
      <UserId>{utilisateur}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{utilisateur}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{commande}</Command>
      <Arguments>{arguments}</Arguments>
      <WorkingDirectory>{dossier}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>
"#
        )
    }

    /// La tâche relue lancera-t-elle cet exe, élevé ? Faux si elle est désactivée (la tâche ou son déclencheur), si
    /// elle vise un autre programme ou si elle ne demande plus les droits les plus élevés.
    pub fn lance_et_activee(xml: &str, exe: &Path) -> bool {
        let commande = xml
            .split_once("<Command>")
            .and_then(|(_, reste)| reste.split_once("</Command>"))
            .map(|(commande, _)| rendre(commande.trim().trim_matches('"')));
        !xml.contains("<Enabled>false</Enabled>")
            && xml.contains("<RunLevel>HighestAvailable</RunLevel>")
            && commande.is_some_and(|vise| {
                installation::chemin_comparable(Path::new(&vise)) == installation::chemin_comparable(exe)
            })
    }

    fn echapper(texte: &str) -> String {
        texte
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }

    fn rendre(texte: &str) -> String {
        texte
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&amp;", "&")
    }

    /// Le planificateur de Windows, par `schtasks` de `System32`. Poser et retirer la tâche demandent les droits
    /// administrateur, que l'appli élevée a.
    #[cfg(windows)]
    pub mod windows {
        use std::io;
        use std::path::Path;
        use std::process::{Command, Output};

        use ::windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
        use ::windows::Win32::Security::Authorization::ConvertSidToStringSidW;
        use ::windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
        use ::windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        use ::windows::core::PWSTR;

        use super::{lance_et_activee, xml};
        use crate::demarrage::windows::systeme32;

        fn schtasks(arguments: &[&std::ffi::OsStr]) -> io::Result<Output> {
            use std::os::windows::process::CommandExt;
            /// Pas de console.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let systeme = systeme32();
            Command::new(systeme.join("schtasks.exe"))
                .args(arguments)
                .current_dir(&systeme)
                .creation_flags(CREATE_NO_WINDOW)
                .output()
        }

        /// La description de la tâche `nom` ; rien si elle n'existe pas. `schtasks` la rend en octets simples : seules
        /// ses parties sans accents sont lues.
        fn lire(nom: &str) -> io::Result<Option<String>> {
            let sortie = schtasks(&["/query".as_ref(), "/tn".as_ref(), nom.as_ref(), "/xml".as_ref()])?;
            Ok(sortie
                .status
                .success()
                .then(|| String::from_utf8_lossy(&sortie.stdout).into_owned()))
        }

        /// Windows lancera-t-il `exe`, élevé, à l'ouverture de session ?
        pub fn est_inscrite(nom: &str, exe: &Path) -> bool {
            lire(nom)
                .ok()
                .flatten()
                .is_some_and(|lue| lance_et_activee(&lue, exe))
        }

        /// Pose, ou remplace, la tâche `nom` qui lance `exe` pour l'utilisateur en cours. Sa description passe par un
        /// fichier de `reserve`, que seuls les administrateurs modifient : écrite dans le profil, un programme sans
        /// droits pourrait la changer avant sa lecture et obtenir une tâche élevée à lui.
        ///
        /// # Errors
        /// Un fichier qui ne s'écrit pas, ou le refus du planificateur (sans les droits administrateur, notamment).
        pub fn inscrire(nom: &str, exe: &Path, reserve: &Path, arguments: &str) -> io::Result<()> {
            if !exe.is_absolute() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "chemin de l'exe attendu en entier",
                ));
            }
            let description = xml(exe, &utilisateur()?, arguments);
            let fichier = reserve.join("tache-demarrage.xml");
            let mut octets = vec![0xFF, 0xFE];
            octets.extend(description.encode_utf16().flat_map(u16::to_le_bytes));
            std::fs::write(&fichier, octets)?;
            let sortie = schtasks(&[
                "/create".as_ref(),
                "/tn".as_ref(),
                nom.as_ref(),
                "/xml".as_ref(),
                fichier.as_os_str(),
                "/f".as_ref(),
            ]);
            let _ = std::fs::remove_file(&fichier);
            reussie(sortie?)
        }

        /// Retire la tâche `nom`. Vrai s'il y en avait une.
        ///
        /// # Errors
        /// Le refus du planificateur.
        pub fn oublier(nom: &str) -> io::Result<bool> {
            if lire(nom)?.is_none() {
                return Ok(false);
            }
            reussie(schtasks(&[
                "/delete".as_ref(),
                "/tn".as_ref(),
                nom.as_ref(),
                "/f".as_ref(),
            ])?)?;
            Ok(true)
        }

        fn reussie(sortie: Output) -> io::Result<()> {
            if sortie.status.success() {
                return Ok(());
            }
            let message = String::from_utf8_lossy(&sortie.stderr).trim().to_owned();
            Err(io::Error::other(format!(
                "le planificateur de tâches a refusé ({}) : {message}",
                sortie.status
            )))
        }

        /// Le SID de l'utilisateur du processus, demandé à son jeton : `%USERNAME%` peut être changé sans droits.
        #[allow(unsafe_code)]
        fn utilisateur() -> io::Result<String> {
            let mut jeton = HANDLE::default();
            // SAFETY : le pseudo-handle du processus en cours est toujours valide ; le jeton ouvert est fermé plus bas.
            unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut jeton) }
                .map_err(io::Error::other)?;
            // Assez grand et aligné pour un `TOKEN_USER` et son SID.
            let mut tampon = [0u64; 32];
            let mut longueur = 0;
            // SAFETY : Windows écrit au plus la taille donnée, dans un tampon qui vit pendant l'appel.
            let lecture = unsafe {
                GetTokenInformation(
                    jeton,
                    TokenUser,
                    Some(tampon.as_mut_ptr().cast()),
                    u32::try_from(std::mem::size_of_val(&tampon)).unwrap_or(0),
                    &raw mut longueur,
                )
            };
            // SAFETY : le jeton ouvert ci-dessus, fermé une seule fois.
            let _ = unsafe { CloseHandle(jeton) };
            lecture.map_err(io::Error::other)?;
            // SAFETY : l'appel a réussi : le tampon commence par un `TOKEN_USER`, dont le SID pointe dans ce tampon.
            let sid = unsafe { (*tampon.as_ptr().cast::<TOKEN_USER>()).User.Sid };
            let mut texte = PWSTR::null();
            // SAFETY : le SID vit autant que le tampon ; Windows alloue la chaîne, libérée juste après sa copie.
            unsafe { ConvertSidToStringSidW(sid, &raw mut texte) }.map_err(io::Error::other)?;
            // SAFETY : Windows vient d'écrire une chaîne UTF-16 terminée par un zéro.
            let copie = unsafe { texte.to_string() }.map_err(io::Error::other);
            // SAFETY : le bloc vient de ConvertSidToStringSidW et n'est libéré qu'ici.
            unsafe { LocalFree(Some(HLOCAL(texte.0.cast()))) };
            copie
        }

        #[cfg(test)]
        mod tests {
            use super::*;

            /// La tâche d'essai est retirée même si le test échoue.
            struct Tache(String);

            impl Drop for Tache {
                fn drop(&mut self) {
                    let _ = oublier(&self.0);
                }
            }

            /// Essai réel du planificateur, sur la machine de la CI seulement : il pose une vraie tâche élevée, ce
            /// qu'un test ne fait pas sur le PC de quelqu'un.
            #[test]
            fn la_tache_se_pose_se_relit_et_se_retire() {
                if std::env::var_os("GITHUB_ACTIONS").is_none() {
                    return;
                }
                let temp = tempfile::tempdir().unwrap();
                let nom = Tache(format!("Aria-Essai-tache-{}", std::process::id()));
                let exe = temp.path().join("Aria-Essai.exe");
                assert!(!est_inscrite(&nom.0, &exe));
                assert!(!oublier(&nom.0).unwrap());
                inscrire(&nom.0, &exe, temp.path(), "--silencieux").unwrap();
                assert!(est_inscrite(&nom.0, &exe), "{:?}", lire(&nom.0));
                assert!(!est_inscrite(&nom.0, &temp.path().join("autre.exe")));
                assert!(!temp.path().join("tache-demarrage.xml").exists());
                assert!(oublier(&nom.0).unwrap());
                assert!(!est_inscrite(&nom.0, &exe));
            }

            #[test]
            fn l_utilisateur_est_un_sid() {
                assert!(utilisateur().unwrap().starts_with("S-1-5-"));
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const EXE: &str = r"C:\Program Files\Aria-Essai\Aria-Essai.exe";

        #[test]
        fn la_tache_lance_l_exe_eleve_en_silencieux() {
            let texte = xml(Path::new(EXE), "S-1-5-21-1", "--silencieux");
            for attendu in [
                r"<Command>C:\Program Files\Aria-Essai\Aria-Essai.exe</Command>",
                "<Arguments>--silencieux</Arguments>",
                "<RunLevel>HighestAvailable</RunLevel>",
                "<UserId>S-1-5-21-1</UserId>",
                "<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>",
            ] {
                assert!(texte.contains(attendu), "{attendu} : {texte}");
            }
            assert!(lance_et_activee(&texte, Path::new(EXE)));
        }

        #[test]
        fn une_tache_desactivee_detournee_ou_sans_droits_ne_compte_pas() {
            let exe = Path::new(EXE);
            let texte = xml(exe, "S-1-5-21-1", "--silencieux");
            let desactivee = texte.replace("<Priority>", "<Enabled>false</Enabled><Priority>");
            assert!(!lance_et_activee(&desactivee, exe));
            let sans_droits = texte.replace("HighestAvailable", "LeastPrivilege");
            assert!(!lance_et_activee(&sans_droits, exe));
            assert!(!lance_et_activee(
                &texte,
                Path::new(r"C:\Ailleurs\Aria-Essai.exe")
            ));
            assert!(!lance_et_activee("", exe));
        }

        #[test]
        fn un_chemin_avec_une_esperluette_se_relit() {
            let exe = Path::new(r"C:\A & B\Aria-Essai.exe");
            let texte = xml(exe, "S-1-5-21-1", "--silencieux");
            assert!(texte.contains("A &amp; B"), "{texte}");
            assert!(lance_et_activee(&texte, exe));
        }
    }
}

/// L'accès au registre, sous `HKEY_CURRENT_USER` : sans droits administrateur.
#[cfg(windows)]
pub mod windows {
    use std::io;
    use std::path::Path;

    #[cfg(any(feature = "fenetre", feature = "droits"))]
    use ::windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

    use super::{CLE_APPROUVES, CLE_RUN, commande_pour, est_actif, lance, nom_valeur};

    /// Le dossier des programmes de Windows (`System32`), demandé à Windows : une variable d'environnement peut être
    /// changée sans droits.
    #[cfg(any(feature = "fenetre", feature = "droits"))]
    #[allow(unsafe_code)]
    pub(crate) fn systeme32() -> std::path::PathBuf {
        let mut tampon = [0u16; 260];
        // SAFETY : Windows écrit au plus la longueur du tampon donné.
        let longueur = unsafe { GetSystemDirectoryW(Some(&mut tampon)) } as usize;
        tampon
            .get(..longueur)
            .filter(|chemin| !chemin.is_empty())
            .map_or_else(
                || std::path::PathBuf::from(r"C:\Windows\System32"),
                |chemin| std::path::PathBuf::from(String::from_utf16_lossy(chemin)),
            )
    }

    /// Windows lancera-t-il cet exe à l'ouverture de session ? Relu à chaque fois. Une entrée qui lance un autre exe
    /// (copie d'avant l'installation, ancienne version) ne compte pas : ce n'est pas cette appli qui démarrerait.
    pub fn est_inscrit() -> bool {
        std::env::current_exe().is_ok_and(|exe| est_inscrit_sous(CLE_RUN, CLE_APPROUVES, &exe))
    }

    /// Au lancement de l'exe installé : si l'entrée de l'appli lance un autre exe, elle lance désormais `exe`. Le
    /// choix de l'utilisateur est gardé, seule la cible suit ; une désactivation faite dans Windows reste. Renvoie
    /// la commande remplacée, rien s'il n'y avait rien à changer.
    ///
    /// # Errors
    /// L'erreur du registre, ou un chemin d'exe qui n'est pas complet.
    pub fn suivre(exe: &Path) -> io::Result<Option<String>> {
        suivre_sous(CLE_RUN, exe)
    }

    /// Lance cet exe à l'ouverture de session. Lève aussi une désactivation faite dans Windows : l'utilisateur
    /// vient de cocher la case.
    ///
    /// # Errors
    /// L'erreur du registre.
    pub fn inscrire(exe: &Path) -> io::Result<()> {
        inscrire_sous(CLE_RUN, CLE_APPROUVES, exe)
    }

    /// Ne lance plus l'appli à l'ouverture de session.
    ///
    /// # Errors
    /// L'erreur du registre.
    pub fn desinscrire() -> io::Result<()> {
        desinscrire_sous(CLE_RUN).map(|_| ())
    }

    /// Retire toute trace du démarrage automatique, pour la désinstallation : l'entrée de `Run`, et la note que
    /// Windows a pu poser dans `StartupApproved`. Sans effet si rien n'existe.
    ///
    /// # Errors
    /// L'erreur du registre.
    pub fn oublier() -> io::Result<()> {
        oublier_et_dire().map(|_| ())
    }

    /// Comme [`oublier`], et dit s'il y avait quelque chose à retirer : vrai si `Run` ou `StartupApproved` avait une
    /// entrée de l'appli. La désinstallation s'en sert pour ne pas annoncer un retrait qui n'a pas eu lieu.
    ///
    /// # Errors
    /// L'erreur du registre.
    pub(crate) fn oublier_et_dire() -> io::Result<bool> {
        oublier_sous(CLE_RUN, CLE_APPROUVES)
    }

    pub(crate) fn est_inscrit_sous(run: &str, approuves: &str, exe: &Path) -> bool {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let commande: Option<String> = hkcu
            .open_subkey(run)
            .ok()
            .and_then(|cle| cle.get_value(nom_valeur()).ok());
        let approuve = hkcu
            .open_subkey(approuves)
            .ok()
            .and_then(|cle| cle.get_raw_value(nom_valeur()).ok())
            .map(|valeur| valeur.bytes.to_vec());
        est_actif(commande.as_deref(), approuve.as_deref())
            && commande.as_deref().is_some_and(|commande| lance(commande, exe))
    }

    pub(crate) fn suivre_sous(run: &str, exe: &Path) -> io::Result<Option<String>> {
        if !exe.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "chemin de l'exe attendu en entier",
            ));
        }
        let cle =
            match RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(run, KEY_READ | KEY_SET_VALUE) {
                Ok(cle) => cle,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(e),
            };
        let commande: String = match cle.get_value(nom_valeur()) {
            Ok(commande) => commande,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        if commande.trim().is_empty() || lance(&commande, exe) {
            return Ok(None);
        }
        cle.set_value(nom_valeur(), &commande_pour(exe))?;
        Ok(Some(commande))
    }

    pub(crate) fn inscrire_sous(run: &str, approuves: &str, exe: &Path) -> io::Result<()> {
        if !exe.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "chemin de l'exe attendu en entier",
            ));
        }
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (cle, _) = hkcu.create_subkey(run)?;
        cle.set_value(nom_valeur(), &commande_pour(exe))?;
        if let Ok(approuve) = hkcu.open_subkey_with_flags(approuves, KEY_SET_VALUE) {
            supprimer_valeur(&approuve)?;
        }
        Ok(())
    }

    /// Vrai si une valeur a été retirée.
    pub(crate) fn desinscrire_sous(run: &str) -> io::Result<bool> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        match hkcu.open_subkey_with_flags(run, KEY_SET_VALUE) {
            Ok(cle) => supprimer_valeur(&cle),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Les deux retraits sont tentés, même si le premier échoue ; la première erreur remonte. Vrai si l'un des deux a
    /// retiré une valeur.
    pub(crate) fn oublier_sous(run: &str, approuves: &str) -> io::Result<bool> {
        let retrait_run = desinscrire_sous(run);
        let retrait_approuves = desinscrire_sous(approuves);
        Ok(retrait_run? | retrait_approuves?)
    }

    /// Supprime la valeur ; sans effet si elle n'existe pas. Vrai si elle existait.
    fn supprimer_valeur(cle: &RegKey) -> io::Result<bool> {
        match cle.delete_value(nom_valeur()) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Des clés à part sous HKCU, jamais celles que lit Windows ; effacées à la fin du test.
        struct ClesDeTest {
            racine: String,
            run: String,
            approuves: String,
        }

        impl ClesDeTest {
            fn nouvelles(nom: &str) -> Self {
                let racine = format!(r"Software\Aria-Essais-{}-{nom}", std::process::id());
                Self {
                    run: format!(r"{racine}\Run"),
                    approuves: format!(r"{racine}\Approuves"),
                    racine,
                }
            }
        }

        impl Drop for ClesDeTest {
            fn drop(&mut self) {
                let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.racine);
            }
        }

        #[test]
        fn inscrire_puis_desinscrire() {
            let cles = ClesDeTest::nouvelles("cycle");
            let exe = Path::new(r"C:\Essai\Aria-Essai.exe");
            assert!(!est_inscrit_sous(&cles.run, &cles.approuves, exe));
            inscrire_sous(&cles.run, &cles.approuves, exe).unwrap();
            assert!(est_inscrit_sous(&cles.run, &cles.approuves, exe));
            let lue: String = RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey(&cles.run)
                .unwrap()
                .get_value(nom_valeur())
                .unwrap();
            assert_eq!(lue, commande_pour(exe));
            desinscrire_sous(&cles.run).unwrap();
            desinscrire_sous(&cles.run).unwrap();
            assert!(!est_inscrit_sous(&cles.run, &cles.approuves, exe));
        }

        #[test]
        fn cocher_leve_la_desactivation_faite_dans_windows() {
            let cles = ClesDeTest::nouvelles("approuve");
            let exe = Path::new(r"C:\Essai\Aria-Essai.exe");
            inscrire_sous(&cles.run, &cles.approuves, exe).unwrap();
            let (approuve, _) = RegKey::predef(HKEY_CURRENT_USER)
                .create_subkey(&cles.approuves)
                .unwrap();
            let desactivee = winreg::RegValue {
                vtype: winreg::enums::RegType::REG_BINARY,
                bytes: vec![3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into(),
            };
            approuve.set_raw_value(nom_valeur(), &desactivee).unwrap();
            assert!(!est_inscrit_sous(&cles.run, &cles.approuves, exe));
            inscrire_sous(&cles.run, &cles.approuves, exe).unwrap();
            assert!(est_inscrit_sous(&cles.run, &cles.approuves, exe));
        }

        #[test]
        fn oublier_retire_run_et_startup_approved() {
            let cles = ClesDeTest::nouvelles("oublier");
            let exe = Path::new(r"C:\Essai\Aria-Essai.exe");
            // Sans rien d'inscrit : rien à retirer, pas d'erreur, et rien n'est annoncé comme retiré.
            assert!(!oublier_sous(&cles.run, &cles.approuves).unwrap());
            inscrire_sous(&cles.run, &cles.approuves, exe).unwrap();
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let (approuve, _) = hkcu.create_subkey(&cles.approuves).unwrap();
            let desactivee = winreg::RegValue {
                vtype: winreg::enums::RegType::REG_BINARY,
                bytes: vec![3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into(),
            };
            approuve.set_raw_value(nom_valeur(), &desactivee).unwrap();
            assert!(oublier_sous(&cles.run, &cles.approuves).unwrap());
            let run = hkcu.open_subkey(&cles.run).unwrap();
            assert!(run.get_raw_value(nom_valeur()).is_err());
            let approuves = hkcu.open_subkey(&cles.approuves).unwrap();
            assert!(approuves.get_raw_value(nom_valeur()).is_err());
            assert!(!oublier_sous(&cles.run, &cles.approuves).unwrap());
        }

        #[test]
        fn un_chemin_relatif_est_refuse() {
            let cles = ClesDeTest::nouvelles("relatif");
            assert!(inscrire_sous(&cles.run, &cles.approuves, Path::new("Aria-Essai.exe")).is_err());
        }

        const INSTALLE: &str = r"C:\Essai\.Aria-Essai\programme\Aria-Essai.exe";

        /// L'entrée qu'aurait laissée l'ancienne version : même nom en minuscules, autre exe.
        fn entree_de_l_ancienne_version(cles: &ClesDeTest) -> String {
            let commande = r#""C:\Essai\.Aria-Essai\Aria-Essai.exe" --silencieux"#.to_owned();
            let (run, _) = RegKey::predef(HKEY_CURRENT_USER)
                .create_subkey(&cles.run)
                .unwrap();
            run.set_value(nom_valeur().to_lowercase(), &commande).unwrap();
            commande
        }

        fn desactiver_dans_windows(cles: &ClesDeTest) {
            let (approuve, _) = RegKey::predef(HKEY_CURRENT_USER)
                .create_subkey(&cles.approuves)
                .unwrap();
            let desactivee = winreg::RegValue {
                vtype: winreg::enums::RegType::REG_BINARY,
                bytes: vec![3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into(),
            };
            approuve.set_raw_value(nom_valeur(), &desactivee).unwrap();
        }

        #[test]
        fn une_entree_qui_lance_un_autre_exe_n_est_pas_active() {
            let cles = ClesDeTest::nouvelles("autre-exe");
            entree_de_l_ancienne_version(&cles);
            assert!(!est_inscrit_sous(&cles.run, &cles.approuves, Path::new(INSTALLE)));
            let ancien = Path::new(r"C:\ESSAI\.aria-essai\Aria-Essai.EXE");
            assert!(est_inscrit_sous(&cles.run, &cles.approuves, ancien));
        }

        #[test]
        fn suivre_reprend_l_entree_vers_l_exe_installe() {
            let cles = ClesDeTest::nouvelles("suivre");
            let avant = entree_de_l_ancienne_version(&cles);
            let installe = Path::new(INSTALLE);
            assert_eq!(suivre_sous(&cles.run, installe).unwrap(), Some(avant));
            assert!(est_inscrit_sous(&cles.run, &cles.approuves, installe));
            let lue: String = RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey(&cles.run)
                .unwrap()
                .get_value(nom_valeur())
                .unwrap();
            assert_eq!(lue, commande_pour(installe));
            // Déjà à jour : rien à changer.
            assert_eq!(suivre_sous(&cles.run, installe).unwrap(), None);
        }

        #[test]
        fn suivre_garde_une_desactivation_faite_dans_windows() {
            let cles = ClesDeTest::nouvelles("suivre-desactive");
            entree_de_l_ancienne_version(&cles);
            desactiver_dans_windows(&cles);
            let installe = Path::new(INSTALLE);
            assert!(suivre_sous(&cles.run, installe).unwrap().is_some());
            assert!(!est_inscrit_sous(&cles.run, &cles.approuves, installe));
        }

        #[test]
        fn suivre_sans_entree_ne_cree_rien() {
            let cles = ClesDeTest::nouvelles("suivre-rien");
            let installe = Path::new(INSTALLE);
            assert_eq!(suivre_sous(&cles.run, installe).unwrap(), None);
            RegKey::predef(HKEY_CURRENT_USER)
                .create_subkey(&cles.run)
                .unwrap();
            assert_eq!(suivre_sous(&cles.run, installe).unwrap(), None);
            let run = RegKey::predef(HKEY_CURRENT_USER).open_subkey(&cles.run).unwrap();
            assert!(run.get_raw_value(nom_valeur()).is_err());
            assert!(suivre_sous(&cles.run, Path::new("Aria-Essai.exe")).is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_commande_met_l_exe_entre_guillemets() {
        let commande = commande_pour(Path::new(r"C:\Users\moi\.Aria-Essai\programme\Aria-Essai.exe"));
        assert_eq!(
            commande,
            r#""C:\Users\moi\.Aria-Essai\programme\Aria-Essai.exe" --silencieux"#
        );
    }

    #[test]
    fn sans_entree_dans_run_rien_ne_demarre() {
        assert!(!est_actif(None, None));
        assert!(!est_actif(Some("  "), None));
    }

    #[test]
    fn une_entree_jamais_touchee_dans_windows_est_active() {
        assert!(est_actif(Some("\"a.exe\" --silencieux"), None));
        assert!(est_actif(Some("\"a.exe\""), Some(&[])));
    }

    #[test]
    fn startup_approved_impair_desactive() {
        assert!(est_actif(Some("a"), Some(&[2, 0, 0])));
        assert!(!est_actif(Some("a"), Some(&[3, 0, 0])));
    }

    #[test]
    fn l_exe_se_lit_dans_la_commande() {
        assert_eq!(
            exe_de(r#""C:\Program Files\Aria\Aria-Essai.exe" --silencieux"#),
            Some(PathBuf::from(r"C:\Program Files\Aria\Aria-Essai.exe"))
        );
        assert_eq!(
            exe_de(r"C:\Aria\Aria-Essai.EXE --silencieux"),
            Some(PathBuf::from(r"C:\Aria\Aria-Essai.EXE"))
        );
        assert_eq!(exe_de("  "), None);
        assert_eq!(exe_de(r#""" --silencieux"#), None);
        assert_eq!(exe_de(r#""C:\sans-fin.exe"#), None);
        assert_eq!(exe_de("rundll32"), None);
    }

    #[test]
    fn la_commande_lance_l_exe_sans_tenir_compte_de_la_casse() {
        let exe = Path::new(r"C:\Users\moi\.Aria-Essai\programme\Aria-Essai.exe");
        assert!(lance(&commande_pour(exe), exe));
        assert!(lance(
            r#""c:\users\MOI\.aria-essai\programme\aria-essai.exe""#,
            exe
        ));
        assert!(!lance(
            r#""C:\Users\moi\.Aria-Essai\Aria-Essai.exe" --silencieux"#,
            exe
        ));
        assert!(!lance("", exe));
    }

    #[test]
    fn la_demande_de_quitter_se_lit_dans_les_arguments() {
        assert!(quitter_demande(["Aria-Essai.exe", "--quitter"]));
        assert!(quitter_demande(["Aria-Essai.exe", "--silencieux", "--QUITTER"]));
        assert!(!quitter_demande(["Aria-Essai.exe"]));
        assert!(!quitter_demande(["Aria-Essai.exe", "--quitter-pas"]));
    }

    #[test]
    fn le_mode_silencieux_se_lit_dans_les_arguments() {
        assert!(est_silencieux(["Aria-Essai.exe", "--silencieux"]));
        assert!(est_silencieux(["Aria-Essai.exe", "--SILENCIEUX"]));
        assert!(!est_silencieux(["Aria-Essai.exe"]));
    }
}
