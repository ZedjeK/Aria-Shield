//! Module « Liens », côté fenêtre (fonction `liens`) : ouvrir dans le navigateur de l'utilisateur une page d'un hôte
//! déclaré par l'appli (voir [`crate::liens`]). L'adresse est vérifiée en entier avant d'être donnée à Windows, qui
//! l'ouvre dans le navigateur par défaut.
//!
//! ```ignore
//! Appli::new(contexte, commandes).liens(&["huggingface.co"]);
//! // Puis, dans l'interface : ouvrirLien('https://huggingface.co/settings/tokens')
//! ```

use std::process::Command;

use tauri::{AppHandle, Manager, Wry, ipc::Invoke};

use super::Etat;
use crate::{journal, liens};

/// Les commandes du module, présentes seulement avec la fonction `liens` (voir `liste.rs`).
pub fn commandes() -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![ouvrir_lien]
}

/// La capacité de la fenêtre principale pour ces commandes, ajoutée au lancement avec les autres.
pub const CAPACITE: &str = include_str!("capacite-liens.json");

/// L'état du module : les hôtes déclarés par l'appli.
pub struct Liens {
    hotes: &'static [&'static str],
}

impl Liens {
    pub fn new(hotes: &'static [&'static str]) -> Self {
        Self { hotes }
    }
}

/// Ouvre une page dans le navigateur de l'utilisateur, si elle est en HTTPS et vers un hôte déclaré. Le journal note
/// l'hôte seulement : l'adresse peut porter des paramètres que l'utilisateur n'a pas à retrouver dans le journal.
///
/// # Errors
/// Une adresse refusée, ou le navigateur qui ne s'ouvre pas.
pub fn ouvrir(app: &AppHandle, adresse: &str) -> Result<(), String> {
    let hotes = app.try_state::<Liens>().map_or(&[][..], |l| l.hotes);
    liens::verifier_adresse(adresse, hotes)?;
    Command::new("explorer")
        .arg(adresse)
        .spawn()
        .map_err(|e| format!("le navigateur n'a pas pu être ouvert : {e}"))?;
    if let Some(etat) = app.try_state::<Etat>() {
        let hote = adresse
            .get(8..)
            .and_then(|reste| reste.split(['/', '?', '#']).next())
            .unwrap_or_default()
            .to_ascii_lowercase();
        journal::consigner(&etat.dossier, "lien", &format!("page ouverte sur {hote}"));
    }
    Ok(())
}

/// Ouvre une page d'un hôte déclaré (voir [`ouvrir`]).
#[tauri::command(rename = "socle_ouvrir_lien")]
fn ouvrir_lien(app: AppHandle, adresse: String) -> Result<(), String> {
    ouvrir(&app, &adresse)
}

#[cfg(test)]
mod tests {
    #[test]
    fn le_gestionnaire_suit_la_liste() {
        let source = include_str!("liens.rs");
        let debut = source.find("generate_handler![").unwrap() + "generate_handler![".len();
        let fin = debut + source[debut..].find(']').unwrap();
        let gestionnaire: Vec<String> = source[debut..fin]
            .split(',')
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(|c| format!("socle_{c}"))
            .collect();
        assert_eq!(gestionnaire, super::super::liste::COMMANDES_LIENS);
    }
}
