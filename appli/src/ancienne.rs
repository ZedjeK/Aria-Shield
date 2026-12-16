//! Ce que la 0.12 a laissé (docs/FICHE.md). Les fichiers du dossier de données se rangent par le socle
//! ([`restes`]). Le reste vit là où le socle ne va pas : la tâche planifiée et la copie dans Program Files, retirées
//! par l'opération élevée [`retirer_eleve`], et les clés de notification du registre, retirées sans droits par
//! [`retirer_notifications`]. Uniquement des noms fixes : rien de ce que l'interface envoie ne choisit une cible.

use std::fs;
use std::path::{Path, PathBuf};

use aria_coeur::ancienne_version::Restes;
use aria_coeur::canal::Client;
use serde_json::{Value, json};

/// Le nom de l'opération élevée.
pub const OPERATION: &str = "retirer-ancienne-version";

const DOSSIER: &str = "Aria Shield";
const EXE: &str = "Aria-Shield.exe";
const TACHE: &str = r"\Aria Shield\Démarrage";

/// Les fichiers de la 0.12 dans le dossier de données : son journal et le profil de son moteur d'affichage.
#[must_use]
pub fn restes() -> Restes {
    Restes {
        dans_le_dossier: ["aria.log", "aria.log.1", "webview"].map(str::to_owned).to_vec(),
        ailleurs: Vec::new(),
        demarrage: Vec::new(),
    }
}

/// Le dossier de la copie que la 0.12 lançait à l'ouverture de session, demandé à Windows et non à
/// l'environnement.
fn dossier_installe() -> Option<PathBuf> {
    aria_coeur::reserve::windows::programmes()
        .ok()
        .map(|programmes| programmes.join(DOSSIER))
}

/// La 0.12 avait-elle sa copie dans Program Files (« Démarrer avec Windows » coché) ?
#[must_use]
pub fn copie_installee() -> bool {
    dossier_installe().is_some_and(|dossier| dossier.join(EXE).is_file())
}

/// Un fichier que la 0.12 écrivait dans son dossier de Program Files.
fn est_un_de_ses_fichiers(nom: &str) -> bool {
    let nom = nom.to_lowercase();
    nom == EXE.to_lowercase()
        || nom == "tache.xml"
        || (nom.starts_with("aria-shield-") && nom.ends_with(".tmp"))
}

/// Retire de `dossier` les fichiers connus de la 0.12, puis le dossier s'il est vide. Jamais de suppression
/// récursive : ce qui n'est pas à elle reste, et se dit.
///
/// # Errors
/// Le dossier est un lien, ne se lit pas, ou un de ses fichiers ne se retire pas.
fn retirer_la_copie(dossier: &Path) -> Result<Vec<String>, String> {
    let illisible = |e: std::io::Error| format!("le dossier de la 0.12 ne se lit pas : {e}");
    if !fs::symlink_metadata(dossier).map_err(illisible)?.is_dir() {
        return Err(
            "le dossier de la 0.12 dans Program Files n'est pas un vrai dossier : rien n'est retiré"
                .to_owned(),
        );
    }
    let mut autres = 0_usize;
    for entree in fs::read_dir(dossier).map_err(illisible)? {
        let entree = entree.map_err(illisible)?;
        let fichier = entree.file_type().map_err(illisible)?.is_file();
        if fichier && est_un_de_ses_fichiers(&entree.file_name().to_string_lossy()) {
            fs::remove_file(entree.path())
                .map_err(|e| format!("la copie de la 0.12 ne se retire pas, ferme-la puis réessaie : {e}"))?;
        } else {
            autres += 1;
        }
    }
    if autres > 0 {
        return Ok(vec![format!(
            "copie de la 0.12 retirée de Program Files ; {autres} élément(s) qui ne sont pas à elle restent"
        )]);
    }
    fs::remove_dir(dossier).map_err(|e| format!("le dossier vide de la 0.12 reste : {e}"))?;
    Ok(vec!["copie de la 0.12 retirée de Program Files".to_owned()])
}

#[cfg(windows)]
mod systeme {
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::Command;

    use windows::Win32::Foundation::{FWP_E_PROVIDER_NOT_FOUND, HANDLE};
    use windows::Win32::NetworkManagement::WindowsFilteringPlatform::{
        FWPM_PROVIDER0, FwpmEngineClose0, FwpmEngineOpen0, FwpmFreeMemory0, FwpmProviderGetByKey0,
    };
    use windows::Win32::System::Rpc::RPC_C_AUTHN_WINNT;
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    use windows::core::{GUID, PCWSTR};

    /// La clé fixe sous laquelle la 0.12 inscrivait son verrou au démarrage dans le pare-feu.
    static VERROU: GUID = GUID::from_u128(0xf77dc011_7581_4d38_bde6_cce478bb9dfb);
    /// `CREATE_NO_WINDOW` : le processus élevé n'a pas de console, `schtasks` n'en ouvre pas.
    const SANS_FENETRE: u32 = 0x0800_0000;

    /// Le verrou au démarrage de la 0.12 est-il posé ? Demande les droits administrateur.
    #[allow(unsafe_code)]
    pub fn verrou_pose() -> Result<bool, String> {
        let echec = |code: u32| format!("le pare-feu de Windows ne répond pas (erreur {code:#010x})");
        let mut moteur = HANDLE::default();
        // SAFETY : aucun nom de serveur, ni identité, ni session ; `moteur` est une variable locale que Windows
        // remplit, fermée plus bas.
        let code = unsafe { FwpmEngineOpen0(PCWSTR::null(), RPC_C_AUTHN_WINNT, None, None, &raw mut moteur) };
        if code != 0 {
            return Err(echec(code));
        }
        let mut fournisseur: *mut FWPM_PROVIDER0 = std::ptr::null_mut();
        // SAFETY : `moteur` vient d'être ouvert, la clé est une constante, `fournisseur` reçoit un pointeur alloué
        // par Windows et libéré juste après.
        let code = unsafe { FwpmProviderGetByKey0(moteur, &raw const VERROU, &raw mut fournisseur) };
        if !fournisseur.is_null() {
            // SAFETY : le pointeur vient de `FwpmProviderGetByKey0` et ne sert plus ensuite.
            unsafe { FwpmFreeMemory0((&raw mut fournisseur).cast()) };
        }
        // SAFETY : `moteur` a été ouvert ci-dessus et n'est plus utilisé après.
        let _ = unsafe { FwpmEngineClose0(moteur) };
        match code {
            0 => Ok(true),
            c if c == FWP_E_PROVIDER_NOT_FOUND.0.cast_unsigned() => Ok(false),
            c => Err(echec(c)),
        }
    }

    /// `schtasks.exe` de System32, jamais cherché dans le PATH, sans fenêtre.
    #[allow(unsafe_code)]
    pub fn schtasks() -> Result<Command, String> {
        let mut tampon = [0_u16; 260];
        // SAFETY : le tampon est local et sa taille est donnée avec lui.
        let longueur = unsafe { GetSystemDirectoryW(Some(&mut tampon)) } as usize;
        let system32 = tampon
            .get(..longueur)
            .filter(|chemin| !chemin.is_empty())
            .ok_or("le dossier système de Windows est introuvable")?;
        let exe = PathBuf::from(String::from_utf16_lossy(system32)).join("schtasks.exe");
        let mut commande = Command::new(exe);
        commande.creation_flags(SANS_FENETRE);
        Ok(commande)
    }
}

#[cfg(not(windows))]
mod systeme {
    use std::process::Command;

    pub fn verrou_pose() -> Result<bool, String> {
        Err("Windows seulement".to_owned())
    }

    pub fn schtasks() -> Result<Command, String> {
        Err("Windows seulement".to_owned())
    }
}

/// Retire la tâche planifiée de la 0.12, si elle existe.
fn retirer_la_tache() -> Result<bool, String> {
    let lancer = |arguments: &[&str]| {
        systeme::schtasks()?
            .args(arguments)
            .output()
            .map_err(|e| format!("le Planificateur de tâches ne répond pas : {e}"))
    };
    if !lancer(&["/Query", "/TN", TACHE])?.status.success() {
        return Ok(false);
    }
    if !lancer(&["/Delete", "/TN", TACHE, "/F"])?.status.success() {
        return Err("la tâche de démarrage de la 0.12 n'a pas pu être retirée".to_owned());
    }
    Ok(true)
}

/// L'opération élevée : retire la tâche et la copie de Program Files. Elle ne reçoit rien. Sans danger quel que soit
/// le demandeur : au pire, la 0.12 ne démarre plus avec Windows.
///
/// # Errors
/// Le verrou au démarrage de la 0.12 est posé (sans elle, plus rien ne le lève à l'ouverture de session), ou Windows
/// refuse un retrait.
pub fn retirer_eleve(_client: &Client, _demande: &Value) -> Result<Value, String> {
    if systeme::verrou_pose()? {
        return Err(
            "le verrou au démarrage de la 0.12 est posé : retire-le d'abord (dans ses Réglages, ou « Aria-Shield.exe \
             --deverrouiller »), sinon plus rien ne rouvrirait Internet à l'ouverture de session"
                .to_owned(),
        );
    }
    let mut faits = Vec::new();
    if retirer_la_tache()? {
        faits.push("tâche de démarrage de la 0.12 retirée".to_owned());
    }
    if let Some(dossier) = dossier_installe().filter(|d| fs::symlink_metadata(d).is_ok()) {
        faits.extend(retirer_la_copie(&dossier)?);
    }
    Ok(json!(faits))
}

/// Les clés de notification que la 0.12 écrivait sous `HKCU` (service de Wails).
#[cfg(windows)]
mod notifications {
    use std::io;

    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    const CLASSE: &str = r"Software\Classes\AppUserModelId\Aria Shield";
    const CLSID: &str = r"Software\Classes\CLSID\";
    const RACINE: &str = r"Software\Aria Shield";
    /// L'identifiant que la bibliothèque de notifications de la 0.12 partage entre toutes ses applis.
    const PARTAGE: &str = "{0F82E845-CB89-4039-BDBF-67CA33254C76}";

    /// Un identifiant entre accolades : rien d'autre ne s'efface sous `CLSID`.
    pub fn est_un_identifiant(texte: &str) -> bool {
        texte.len() == 38
            && texte.char_indices().all(|(rang, c)| match rang {
                0 => c == '{',
                37 => c == '}',
                9 | 14 | 19 | 24 => c == '-',
                _ => c.is_ascii_hexdigit(),
            })
    }

    pub fn presentes() -> bool {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(CLASSE).is_ok()
    }

    /// La commande inscrite sous `cle` lance-t-elle un exe d'Aria Shield ?
    fn lance_aria_shield(cle: &str) -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(cle)
            .and_then(|c| c.get_value::<String, _>(""))
            .is_ok_and(|commande| commande.to_lowercase().contains(r"\aria-shield.exe"))
    }

    pub fn retirer() -> io::Result<bool> {
        if !presentes() {
            return Ok(false);
        }
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let effacer = |cle: &str| match hkcu.delete_subkey(cle) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
        let propre: Option<String> = hkcu
            .open_subkey(CLASSE)
            .and_then(|c| c.get_value("CustomActivator"))
            .ok()
            .filter(|g: &String| est_un_identifiant(g));
        if let Some(identifiant) = propre {
            effacer(&format!(r"{CLSID}{identifiant}\LocalServer32"))?;
            effacer(&format!("{CLSID}{identifiant}"))?;
        }
        if lance_aria_shield(&format!(r"{CLSID}{PARTAGE}\LocalServer32")) {
            effacer(&format!(r"{CLSID}{PARTAGE}\LocalServer32"))?;
            effacer(&format!("{CLSID}{PARTAGE}"))?;
        }
        effacer(&format!(r"{RACINE}\NotificationCategories"))?;
        effacer(RACINE)?;
        effacer(CLASSE)?;
        Ok(true)
    }
}

#[cfg(not(windows))]
mod notifications {
    pub fn presentes() -> bool {
        false
    }

    pub fn retirer() -> std::io::Result<bool> {
        Ok(false)
    }
}

/// Reste-t-il de la 0.12 quelque chose que le socle ne range pas ?
#[must_use]
pub fn presente() -> bool {
    copie_installee() || notifications::presentes()
}

/// Retire les clés de notification de la 0.12 ; `true` s'il y en avait.
///
/// # Errors
/// Le registre refuse.
pub fn retirer_notifications() -> std::io::Result<bool> {
    notifications::retirer()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_restes_declares_passent_le_controle_du_socle() {
        let dossier = aria_coeur::Dossier::a(std::env::temp_dir().join("aria-shield-restes"));
        restes().verifier(&dossier).unwrap();
    }

    #[test]
    fn seuls_les_fichiers_de_la_0_12_sont_retires() {
        let temp = std::env::temp_dir().join(format!("aria-shield-copie-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);
        fs::create_dir_all(temp.join("sous-dossier")).unwrap();
        for nom in ["Aria-Shield.exe", "tache.xml", "Aria-Shield-12.tmp", "a-moi.txt"] {
            fs::write(temp.join(nom), b"x").unwrap();
        }

        let faits = retirer_la_copie(&temp).unwrap();

        assert!(faits.iter().any(|f| f.contains("2 élément")), "{faits:?}");
        assert!(temp.join("a-moi.txt").is_file() && temp.join("sous-dossier").is_dir());
        assert!(!temp.join("Aria-Shield.exe").exists() && !temp.join("tache.xml").exists());
        fs::remove_dir_all(&temp).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn seul_un_identifiant_entre_accolades_designe_une_cle() {
        assert!(notifications::est_un_identifiant(
            "{0F82E845-CB89-4039-BDBF-67CA33254C76}"
        ));
        for faux in [
            "",
            "{..}",
            r"{0F82E845-CB89-4039-BDBF-67CA3325\C76}",
            "0F82E845-CB89-4039-BDBF-67CA33254C76",
        ] {
            assert!(!notifications::est_un_identifiant(faux), "{faux}");
        }
    }
}
