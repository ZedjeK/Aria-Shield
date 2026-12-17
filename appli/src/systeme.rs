//! Lancer un programme depuis le processus élevé sans lui passer l'environnement du compte : des variables qu'un
//! programme sans droits règle (`OPENSSL_CONF`, chemins de modules…) peuvent faire charger du code à celui qui les lit.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows::Win32::System::SystemInformation::{GetSystemDirectoryW, GetSystemWindowsDirectoryW};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

fn dossier(lire: impl FnOnce(&mut [u16]) -> u32) -> Option<PathBuf> {
    let mut tampon = [0_u16; 260];
    let longueur = lire(&mut tampon) as usize;
    let chemin = tampon.get(..longueur).filter(|c| !c.is_empty())?;
    Some(PathBuf::from(OsString::from_wide(chemin)))
}

/// Le dossier `System32`, demandé à Windows.
#[must_use]
#[allow(unsafe_code)]
pub fn system32() -> Option<PathBuf> {
    // SAFETY : un tampon local, sa taille passée avec lui.
    dossier(|t| unsafe { GetSystemDirectoryW(Some(t)) })
}

/// `programme` prêt à lancer : sans fenêtre, avec pour tout environnement le dossier de Windows.
#[must_use]
#[allow(unsafe_code)]
pub fn commande(programme: &Path) -> Command {
    // SAFETY : un tampon local, sa taille passée avec lui.
    let windows = dossier(|t| unsafe { GetSystemWindowsDirectoryW(Some(t)) });
    let mut commande = Command::new(programme);
    commande.env_clear().creation_flags(CREATE_NO_WINDOW.0);
    if let Some(windows) = windows {
        commande.env("SystemRoot", &windows).env("windir", &windows);
    }
    commande
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_environnement_du_compte_ne_passe_pas() {
        let invite = system32().unwrap().join("cmd.exe");
        // `PATH` et `USERPROFILE` existent chez l'appelant : l'enfant ne doit pas les voir.
        assert!(std::env::var_os("USERPROFILE").is_some());
        let sortie = commande(&invite).args(["/c", "set"]).output().unwrap();
        let vu = String::from_utf8_lossy(&sortie.stdout).to_uppercase();
        assert!(vu.contains("SYSTEMROOT="), "{vu}");
        assert!(!vu.contains("USERPROFILE=") && !vu.contains("OPENSSL"), "{vu}");
    }
}
