//! Module « Échanges entre applis », côté fenêtre (fonction `echanges`) : le service de l'appli, son annonce dans le
//! dossier commun, et l'accord de l'utilisateur pour une action.
//!
//! ```ignore
//! Appli::new(…).echanges(8500, &[Echange { nom: "ajouter-note", description: "Ajouter une note",
//!     genre: Genre::Action, faire: ajouter_note }])
//! ```
//!
//! Une action demandée par une autre appli ramène la fenêtre et pose le dialogue « Une autre appli demande… » ; sans
//! réponse en une minute, c'est un refus. Chaque action, acceptée ou non, est notée au journal.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State, Wry, ipc::Invoke};

use super::{Etat, FENETRE, ramener};
use crate::commun::Commun;
use crate::echanges::{Accord, Echange, Genre, Service};
use crate::{identite, journal};

/// Les commandes du module, présentes seulement avec la fonction `echanges` (voir `liste.rs`).
pub fn commandes() -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![lire_echanges, repondre_echange]
}

/// Le temps laissé à l'utilisateur pour accepter une action.
const ATTENTE_ACCORD: Duration = Duration::from_secs(60);

/// L'état du module : ce que l'appli propose, son port préféré, le service en marche et les accords en attente.
pub struct Echanges {
    port: u16,
    proposes: Vec<Echange>,
    service: Mutex<Option<Service>>,
    en_attente: Arc<Mutex<HashMap<u64, Sender<bool>>>>,
    suivant: Arc<AtomicU64>,
}

impl Echanges {
    pub fn new(port: u16, proposes: &[Echange]) -> Self {
        Self {
            port,
            proposes: proposes
                .iter()
                .copied()
                .filter(|e| crate::echanges::nom_valide(e.nom))
                .collect(),
            service: Mutex::new(None),
            en_attente: Arc::new(Mutex::new(HashMap::new())),
            suivant: Arc::new(AtomicU64::new(1)),
        }
    }
}

/// Ce que la fenêtre montre pour une action à accepter.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DemandeAccord {
    numero: u64,
    appelant: String,
    description: String,
    /// La demande, en JSON lisible, coupée à 2 000 caractères.
    details: String,
}

/// Démarre le service et l'annonce (au lancement de la fenêtre principale). Une appli sans échange déclaré n'écoute
/// rien.
pub fn demarrer(app: &AppHandle) {
    let Some(module) = app.try_state::<Echanges>() else {
        return;
    };
    if module.proposes.is_empty() {
        return;
    }
    let dossier = app.state::<Etat>().dossier.clone();
    let accord = accord(app, &module);
    let mut service = match Service::demarrer(module.port, module.proposes.clone(), accord) {
        Ok(service) => service,
        Err(e) => {
            journal::consigner(&dossier, "échanges", &format!("service non démarré : {e}"));
            return;
        }
    };
    let annonce = Commun::du_profil().map_err(|e| e.to_string()).and_then(|commun| {
        service
            .annoncer(commun.racine(), identite::identite().nom)
            .map_err(|e| e.to_string())
    });
    let ou = if service.port_fixe {
        format!("127.0.0.1:{}", service.port)
    } else {
        format!(
            "127.0.0.1:{} (port {} pris : port libre)",
            service.port, module.port
        )
    };
    let bilan = match annonce {
        Ok(()) => format!("service sur {ou}, annoncé dans le dossier commun"),
        Err(e) => format!("service sur {ou}, mais pas annoncé : {e}"),
    };
    journal::consigner(&dossier, "échanges", &bilan);
    *module.service.lock().unwrap_or_else(PoisonError::into_inner) = Some(service);
}

/// Arrête le service et retire son annonce (à la fermeture de l'appli).
pub fn arreter(app: &AppHandle) {
    if let Some(module) = app.try_state::<Echanges>()
        && let Some(mut service) = module
            .service
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    {
        service.arreter();
    }
}

/// L'accord de l'utilisateur : la fenêtre revient, le dialogue pose la question, la réponse arrive par
/// [`repondre_echange`].
fn accord(app: &AppHandle, module: &Echanges) -> Accord {
    let app = app.clone();
    let en_attente = module.en_attente.clone();
    let suivant = module.suivant.clone();
    Arc::new(move |appelant: &str, echange: &Echange, demande: &Value| {
        let numero = suivant.fetch_add(1, Ordering::SeqCst);
        let (reponse, attente) = mpsc::channel();
        en_attente
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(numero, reponse);
        let mut details = serde_json::to_string_pretty(demande).unwrap_or_default();
        if details.chars().count() > 2000 {
            details = details.chars().take(1999).collect::<String>() + "…";
        }
        ramener(&app);
        let _ = app.emit_to(
            FENETRE,
            "echange-a-accepter",
            DemandeAccord {
                numero,
                appelant: appelant.to_owned(),
                description: echange.description.to_owned(),
                details,
            },
        );
        let accepte = attente.recv_timeout(ATTENTE_ACCORD).unwrap_or(false);
        en_attente
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&numero);
        let _ = app.emit_to(FENETRE, "echange-traite", numero);
        let dossier = &app.state::<Etat>().dossier;
        journal::consigner(
            dossier,
            "échanges",
            &format!(
                "« {} » demandé par {appelant} : {}",
                echange.description,
                if accepte { "accepté" } else { "refusé" }
            ),
        );
        accepte
    })
}

/// La réponse de l'utilisateur à une demande d'action.
#[tauri::command(rename = "socle_repondre_echange")]
pub fn repondre_echange(module: State<'_, Echanges>, numero: u64, accepte: bool) {
    if let Some(reponse) = module
        .en_attente
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&numero)
    {
        let _ = reponse.send(accepte);
    }
}

/// Un échange proposé, tel que les Paramètres le montrent.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatEchanges {
    /// L'adresse du service, s'il tourne.
    adresse: Option<String>,
    proposes: Vec<(String, String, Genre)>,
}

/// Le service et ce qu'il propose.
#[tauri::command(rename = "socle_lire_echanges")]
pub fn lire_echanges(module: State<'_, Echanges>) -> EtatEchanges {
    let service = module.service.lock().unwrap_or_else(PoisonError::into_inner);
    EtatEchanges {
        adresse: service.as_ref().map(|s| format!("127.0.0.1:{}", s.port)),
        proposes: module
            .proposes
            .iter()
            .map(|e| (e.nom.to_owned(), e.description.to_owned(), e.genre))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn le_gestionnaire_suit_la_liste() {
        let source = include_str!("echanges.rs");
        let debut = source.find("generate_handler![").unwrap() + "generate_handler![".len();
        let fin = debut + source[debut..].find(']').unwrap();
        let mut gestionnaire: Vec<String> = source[debut..fin]
            .split(',')
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(|c| format!("socle_{c}"))
            .collect();
        let mut liste = super::super::liste::COMMANDES_ECHANGES.to_vec();
        gestionnaire.sort_unstable();
        liste.sort_unstable();
        assert_eq!(gestionnaire, liste);
    }
}
