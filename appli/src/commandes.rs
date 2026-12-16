//! Les commandes de l'appli que l'interface peut appeler, en plus de celles du socle. Chacune doit aussi figurer
//! dans build.rs et dans capabilities\principale.json, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.

use aria_coeur::fenetre::{Etat, droits, taches};
use aria_coeur::journal;
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::ancienne;
use crate::disque::{self, Espace};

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

/// Exemple d'action à remplacer : la place sur le disque du dossier de données. Lecture seule. Elle passe par une
/// tâche du socle (`taches::commencer`) : pastille cyan et progression pendant qu'elle tourne, comme toute opération
/// qui peut durer.
// Sur un fil à part : une mesure lente ne fige pas la fenêtre.
#[tauri::command(async)]
pub fn mesurer_disque(app: AppHandle, etat: State<'_, Etat>) -> Result<Espace, String> {
    let tache = taches::commencer(&app, "Mesure du disque");
    tache.avancer(None, "lecture de la place libre");
    let espace = match disque::espace(etat.dossier.racine()) {
        Ok(espace) => espace,
        Err(e) => {
            let raison = format!("mesure impossible : {e}");
            tache.finir(Err(raison.clone()));
            return Err(raison);
        }
    };
    let bilan = format!("disque : {} octets libres sur {}", espace.libre, espace.total);
    journal::consigner(&etat.dossier, "mesure", &bilan);
    tache.finir(Ok(bilan));
    Ok(espace)
}

/// Exemple à retirer de l'appli réelle : une tâche de 10 secondes en 50 pas, pour vérifier pendant la recette la
/// progression, l'annulation et une fenêtre qui ne fige pas. Elle n'écrit rien, sauf sa ligne au journal.
#[tauri::command(async)]
pub fn essayer_tache_longue(app: AppHandle, etat: State<'_, Etat>) -> Result<String, String> {
    const PAS: u32 = 50;
    let tache = taches::commencer(&app, "Essai de tâche longue");
    for pas in 1..=PAS {
        if tache.annulee() {
            let bilan = format!("essai de tâche longue : annulé au pas {pas} sur {PAS}");
            journal::consigner(&etat.dossier, "essai", &bilan);
            tache.finir(Err("annulée".to_owned()));
            return Err(bilan);
        }
        tache.avancer(
            Some(f64::from(pas - 1) / f64::from(PAS)),
            &format!("pas {pas} sur {PAS}"),
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let bilan = format!("essai de tâche longue : {PAS} pas faits");
    journal::consigner(&etat.dossier, "essai", &bilan);
    tache.finir(Ok(bilan.clone()));
    Ok(bilan)
}
