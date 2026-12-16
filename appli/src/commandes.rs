//! Les commandes de l'appli que l'interface peut appeler, en plus de celles du socle. Chacune doit aussi figurer
//! dans build.rs et dans capabilities\principale.json, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.

use aria_coeur::fenetre::{Etat, droits};
use aria_coeur::journal;
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::ancienne;

/// Reste-t-il de la 0.12 quelque chose à retirer hors du dossier de données ? Lecture seule.
#[tauri::command]
pub fn etat_ancienne_version() -> bool {
    ancienne::presente()
}

/// Retire ce que la 0.12 a laissé hors du dossier de données : sa tâche de démarrage et sa copie (processus élevé,
/// accord de Windows), puis ses clés de notification. Rend une ligne par retrait.
// Sur un fil à part : la fenêtre ne fige pas pendant que Windows demande l'accord.
#[tauri::command(async)]
pub fn retirer_ancienne_version(app: AppHandle, etat: State<'_, Etat>) -> Result<Vec<String>, String> {
    let mut faits: Vec<String> = Vec::new();
    if ancienne::copie_installee() {
        let reponse = droits::demander_eleve(&app, ancienne::OPERATION, Value::Null)?;
        faits = serde_json::from_value(reponse)
            .map_err(|_| "réponse illisible du processus élevé : relance l'appli".to_owned())?;
    }
    if ancienne::retirer_notifications()
        .map_err(|e| format!("les clés de notification de la 0.12 restent : {e}"))?
    {
        faits.push("clés de notification de la 0.12 retirées".to_owned());
    }
    for fait in &faits {
        journal::consigner(&etat.dossier, "ancienne version", fait);
    }
    Ok(faits)
}
