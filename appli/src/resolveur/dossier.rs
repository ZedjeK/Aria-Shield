//! `%ProgramData%\AriaShield` : la configuration, la clé racine et le journal d'Unbound, la liste de blocage et la
//! photo du DNS. Unbound tourne avec les droits : ce dossier n'est modifiable que par le système et les
//! administrateurs. Un dossier déjà là qui n'est pas à eux est mis de côté, jamais repris.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::CreateDirectoryW;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_ProgramData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::core::PCWSTR;

/// Propriétaire : les administrateurs ; accès complet au système et à eux seuls, sans héritage.
const RESERVE: &str = "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";

fn large(texte: &std::ffi::OsStr) -> Vec<u16> {
    texte.encode_wide().chain(Some(0)).collect()
}

/// `%ProgramData%`, demandé à Windows et non à l'environnement.
#[allow(unsafe_code)]
fn program_data() -> Result<PathBuf, String> {
    // SAFETY : un identifiant de dossier connu, pour le compte courant ; la chaîne rendue est libérée ci-dessous.
    let chemin = unsafe { SHGetKnownFolderPath(&FOLDERID_ProgramData, KF_FLAG_DEFAULT, None) }
        .map_err(|e| format!("le dossier ProgramData est introuvable : {e}"))?;
    // SAFETY : chaîne terminée par un zéro, rendue par Windows.
    let texte = unsafe { chemin.to_string() };
    // SAFETY : libérée une seule fois, comme le demande l'API.
    unsafe { CoTaskMemFree(Some(chemin.as_ptr().cast())) };
    texte
        .map(PathBuf::from)
        .map_err(|e| format!("le dossier ProgramData est illisible : {e}"))
}

/// Crée `dossier` avec ses droits déjà posés : aucun instant où un autre pourrait y écrire.
#[allow(unsafe_code)]
fn creer_reserve(dossier: &Path) -> Result<bool, String> {
    let sddl = large(RESERVE.as_ref());
    let mut descripteur = PSECURITY_DESCRIPTOR::default();
    // SAFETY : la chaîne se termine par un zéro ; `descripteur` est local.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(sddl.as_ptr()),
            SDDL_REVISION_1,
            &raw mut descripteur,
            None,
        )
    }
    .map_err(|e| format!("droits du dossier refusés : {e}"))?;
    let attributs = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
        lpSecurityDescriptor: descripteur.0,
        bInheritHandle: false.into(),
    };
    let nom = large(dossier.as_os_str());
    // SAFETY : chaîne terminée par un zéro, attributs locaux vivants pendant l'appel.
    let cree = unsafe { CreateDirectoryW(PCWSTR(nom.as_ptr()), Some(&raw const attributs)) };
    // SAFETY : lecture du code d'erreur du fil, avant tout autre appel.
    let code = unsafe { GetLastError() };
    // SAFETY : descripteur alloué par la conversion, libéré une seule fois.
    unsafe { LocalFree(Some(HLOCAL(descripteur.0))) };
    match cree {
        Ok(()) => Ok(true),
        Err(_) if code == ERROR_ALREADY_EXISTS => Ok(false),
        Err(e) => Err(format!("« {} » ne se crée pas : {e}", dossier.display())),
    }
}

/// Le dossier réservé `dossier`, créé au besoin. Celui qui existe sans être réservé est renommé avec la date.
pub fn preparer_la(dossier: &Path) -> Result<(), String> {
    if creer_reserve(dossier)? {
        return Ok(());
    }
    let reserve = matches!(
        aria_coeur::reserve::windows::pourquoi_non_reserve(dossier),
        Ok(None)
    );
    if reserve {
        return Ok(());
    }
    let secondes = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut nom = dossier.as_os_str().to_owned();
    nom.push(format!(".suspect-{secondes}"));
    std::fs::rename(dossier, PathBuf::from(nom))
        .map_err(|e| format!("« {} » est suspect et ne s'écarte pas : {e}", dossier.display()))?;
    if creer_reserve(dossier)? {
        Ok(())
    } else {
        Err(format!("« {} » réapparaît : rien n'est lancé", dossier.display()))
    }
}

/// Le dossier d'Aria Shield dans ProgramData, prêt à l'emploi.
///
/// # Errors
/// Il ne se crée pas, ou un dossier suspect ne s'écarte pas.
pub fn preparer() -> Result<PathBuf, String> {
    let dossier = program_data()?.join("AriaShield");
    preparer_la(&dossier)?;
    Ok(dossier)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    #[ignore = "demande les droits administrateur : à jouer dans Windows Sandbox"]
    fn un_dossier_suspect_est_ecarte_et_le_neuf_est_reserve() {
        assert_eq!(std::env::var("USERNAME").as_deref(), Ok("WDAGUtilityAccount"));
        let base = program_data().unwrap().join("aria-essai-dossier");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("piege.txt"), "x").unwrap();
        // Créé par un administrateur sous ProgramData, il hérite de droits ouverts aux utilisateurs.
        preparer_la(&base).unwrap();
        assert!(!base.join("piege.txt").exists());
        assert!(matches!(
            aria_coeur::reserve::windows::pourquoi_non_reserve(&base),
            Ok(None)
        ));
    }
}
