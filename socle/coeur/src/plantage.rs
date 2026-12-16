//! Un plantage noté : le crochet de panique de l'appli écrit une ligne « plantage » au journal (le message et
//! l'endroit du code), puis laisse la panique suivre son cours.
//!
//! L'exe est compilé avec `panic = "abort"` : sans ce crochet, une panique ferme l'appli sans un mot et sans une
//! ligne au journal (code de sortie 0xc0000409). Aria Vault 0.9.0 se fermait ainsi à la demande d'un certificat, et
//! il avait fallu relancer l'exe en capturant sa sortie d'erreur pour lire la cause.
//!
//! Le message d'une panique va au journal tel quel, coupé à [`MESSAGE_MAX`] caractères : un message de panique ne
//! contient jamais de secret, comme toute ligne du journal.

use std::panic::{self, PanicHookInfo};

use crate::{Dossier, journal};

/// Le plus de caractères gardés du message d'une panique.
pub const MESSAGE_MAX: usize = 300;

/// Le genre de l'opération notée au journal.
pub const GENRE: &str = "plantage";

/// La ligne du journal d'une panique : son message, coupé à [`MESSAGE_MAX`] caractères, et l'endroit du code.
pub fn decrire(message: &str, endroit: Option<(&str, u32)>) -> String {
    let message = message.trim();
    let mut texte: String = message.chars().take(MESSAGE_MAX).collect();
    if message.chars().count() > MESSAGE_MAX {
        texte.push('…');
    }
    if texte.is_empty() {
        texte.push_str("panique sans message");
    }
    match endroit {
        Some((fichier, ligne)) => format!("{texte} ({fichier}:{ligne})"),
        None => texte,
    }
}

/// Le message d'une panique : le texte de `panic!`, ou rien si elle porte autre chose.
fn message_de(info: &PanicHookInfo<'_>) -> String {
    let charge = info.payload();
    charge
        .downcast_ref::<&str>()
        .map(|texte| (*texte).to_owned())
        .or_else(|| charge.downcast_ref::<String>().cloned())
        .unwrap_or_default()
}

/// Pose le crochet : chaque panique, sur n'importe quel fil, est notée au journal de `dossier`, puis `apres` reçoit la
/// ligne notée (la fenêtre la montre dans une boîte de Windows), puis le crochet précédent s'exécute (il écrit la
/// panique sur la sortie d'erreur). Un journal en cours d'écriture au moment de la panique n'est pas attendu.
pub fn noter(dossier: Dossier, apres: impl Fn(&str) + Send + Sync + 'static) {
    let precedent = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let endroit = info.location().map(|lieu| (lieu.file(), lieu.line()));
        let ligne = decrire(&message_de(info), endroit);
        journal::consigner_si_libre(&dossier, GENRE, &ligne);
        apres(&ligne);
        precedent(info);
    }));
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn la_ligne_dit_le_message_et_l_endroit() {
        assert_eq!(
            decrire("uri scheme is https", Some(("src/dns/http.rs", 42))),
            "uri scheme is https (src/dns/http.rs:42)"
        );
        assert_eq!(decrire("  ", None), "panique sans message");
    }

    #[test]
    fn un_long_message_est_coupe() {
        let ligne = decrire(&"é".repeat(MESSAGE_MAX + 50), None);
        assert_eq!(ligne.chars().count(), MESSAGE_MAX + 1);
        assert!(ligne.ends_with('…'));
    }

    #[test]
    fn une_panique_va_au_journal_quand_il_est_libre() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        // Un verrou à lui : celui du journal est pris sans cesse par les autres tests.
        let ligne = decrire("perdu", Some(("src/dns/http.rs", 42)));
        assert!(journal::ecrire_si_libre(&Mutex::new(()), &dossier, GENRE, &ligne));
        let lignes = journal::lire(&dossier);
        assert_eq!(
            lignes.last().map(|o| (o.genre.as_str(), o.bilan.as_str())),
            Some(("plantage", "perdu (src/dns/http.rs:42)"))
        );
    }
}
