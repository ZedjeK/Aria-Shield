//! Les commandes de l'appli que l'interface peut appeler, en plus de celles du socle. Chacune doit aussi figurer
//! dans build.rs et dans capabilities\principale.json, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.

use std::path::PathBuf;

use aria_coeur::fenetre::{Etat, droits, fichiers};
use aria_coeur::journal;
use aria_coeur::secrets::{Coffre, Dpapi};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::ancienne;
use crate::profils::{self, conf, saisie};

/// Le nombre de fichiers `.conf` au plus pour un import.
const FICHIERS_MAX: usize = 40;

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

/// Les champs refusés (aucun quand le profil est enregistré) et le carnet tel qu'il est.
#[derive(Serialize)]
pub struct Enregistrement {
    erreurs: saisie::Erreurs,
    profils: Vec<profils::Vue>,
}

/// Le sort d'un fichier importé.
#[derive(Serialize)]
pub struct Importe {
    fichier: String,
    reussi: bool,
    /// La raison du refus, vide quand le profil est ajouté.
    message: String,
    notes: Vec<String>,
}

#[derive(Serialize)]
pub struct Import {
    fichiers: Vec<Importe>,
    profils: Vec<profils::Vue>,
}

fn coffre(etat: &Etat) -> Coffre<'static, Dpapi> {
    Coffre::du_dossier(&etat.dossier, &Dpapi)
}

fn carnet(etat: &Etat) -> Vec<profils::Vue> {
    profils::lister(&etat.dossier, &coffre(etat))
}

// Les commandes des profils tournent toutes sur le fil de la fenêtre : elles se suivent, et aucune n'écrit par-dessus
// une autre ni par-dessus les Paramètres.

/// Les profils VPN, sans aucune clé.
#[tauri::command]
pub fn lire_profils(etat: State<'_, Etat>) -> Vec<profils::Vue> {
    carnet(&etat)
}

/// Ajoute un profil (`id` absent) ou le remplace.
#[tauri::command]
pub fn enregistrer_profil(
    etat: State<'_, Etat>,
    id: Option<String>,
    saisie: saisie::Saisie,
) -> Result<Enregistrement, String> {
    let erreurs = profils::enregistrer(&etat.dossier, &coffre(&etat), id.as_deref(), &saisie)?;
    if erreurs.is_empty() {
        let geste = if id.is_some() { "modifié" } else { "ajouté" };
        journal::consigner(&etat.dossier, "vpn", &format!("profil {geste}"));
    }
    Ok(Enregistrement {
        erreurs,
        profils: carnet(&etat),
    })
}

/// Importe des fichiers `.conf` que l'utilisateur a choisis ; chacun devient un profil.
#[tauri::command]
pub fn importer_profils(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemins: Vec<PathBuf>,
) -> Result<Import, String> {
    if chemins.len() > FICHIERS_MAX {
        return Err(format!("{FICHIERS_MAX} fichiers au plus à la fois"));
    }
    let importes: Vec<Importe> = chemins
        .iter()
        .map(|chemin| {
            let nom = conf::nom_du_fichier(chemin);
            let resultat = if fichiers::accorde(&app, chemin) {
                conf::lire_fichier(chemin)
                    .map_err(str::to_owned)
                    .and_then(|texte| profils::importer(&etat.dossier, &coffre(&etat), &nom, &texte))
            } else {
                Err("fichier non choisi par toi".to_owned())
            };
            let reussi = resultat.is_ok();
            let (message, notes) = match resultat {
                Ok(notes) => (String::new(), notes),
                Err(message) => (message, Vec::new()),
            };
            Importe {
                fichier: nom,
                reussi,
                message,
                notes,
            }
        })
        .collect();
    let ajoutes = importes.iter().filter(|i| i.reussi).count();
    let bilan = format!(
        "import : {ajoutes} ajouté(s), {} refusé(s)",
        importes.len() - ajoutes
    );
    journal::consigner(&etat.dossier, "vpn", &bilan);
    Ok(Import {
        fichiers: importes,
        profils: carnet(&etat),
    })
}

/// Retire un profil et ses clés.
#[tauri::command]
pub fn supprimer_profil(etat: State<'_, Etat>, id: String) -> Result<Vec<profils::Vue>, String> {
    profils::supprimer(&etat.dossier, &coffre(&etat), &id)?;
    journal::consigner(&etat.dossier, "vpn", "profil supprimé");
    Ok(carnet(&etat))
}

/// Choisit le profil que la protection utilisera.
#[tauri::command]
pub fn choisir_profil(etat: State<'_, Etat>, id: String) -> Result<Vec<profils::Vue>, String> {
    profils::choisir(&etat.dossier, &id)?;
    journal::consigner(&etat.dossier, "vpn", "profil actif changé");
    Ok(carnet(&etat))
}
