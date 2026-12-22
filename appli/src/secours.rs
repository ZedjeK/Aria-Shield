//! `Aria-Shield.exe --deverrouiller` : retire le verrou au démarrage, sans fenêtre ni instance unique. C'est la sortie
//! de secours quand l'appli ne s'ouvre plus et que rien ne sort.

use std::os::windows::ffi::OsStrExt;

use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MessageBoxW, SW_SHOWNORMAL,
};
use windows::core::{PCWSTR, w};

use crate::coupe_circuit::verrou;

pub const ARGUMENT: &str = "--deverrouiller";

fn large(texte: &std::ffi::OsStr) -> Vec<u16> {
    texte.encode_wide().chain(Some(0)).collect()
}

#[allow(unsafe_code)]
fn dire(texte: &str, erreur: bool) {
    let texte = large(texte.as_ref());
    let icone = if erreur { MB_ICONERROR } else { MB_ICONINFORMATION };
    // SAFETY : deux chaînes terminées par un zéro, vivantes pendant l'appel.
    unsafe { MessageBoxW(None, PCWSTR(texte.as_ptr()), w!("Aria Shield"), MB_OK | icone) };
}

/// Sans les droits, relance la même commande avec l'accord de Windows ; avec eux, retire le verrou et le dit.
#[allow(unsafe_code)]
pub fn deverrouiller() {
    // SAFETY : sans argument.
    if !unsafe { IsUserAnAdmin() }.as_bool() {
        let Ok(exe) = std::env::current_exe() else {
            dire("L'exe d'Aria Shield est introuvable.", true);
            return;
        };
        let exe = large(exe.as_os_str());
        let argument = large(ARGUMENT.as_ref());
        // SAFETY : chaînes terminées par un zéro ; l'exe est le nôtre et l'argument est constant.
        unsafe {
            ShellExecuteW(
                None,
                w!("runas"),
                PCWSTR(exe.as_ptr()),
                PCWSTR(argument.as_ptr()),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
        return;
    }
    match verrou::retirer() {
        // Le DNS ne se touche pas ici : une protection peut encore tourner et s'en servir.
        Ok(()) => dire(
            "Verrou retiré : Aria Shield ne bloque plus ta connexion.\n\nSi les sites ne s'ouvrent toujours pas, ouvre \
             Aria Shield et choisis « Remettre mon DNS » sur l'Accueil.",
            false,
        ),
        Err(e) => dire(&format!("Le verrou n'a pas pu être retiré : {e}"), true),
    }
}
