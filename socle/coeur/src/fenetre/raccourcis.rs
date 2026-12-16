//! Module « Raccourcis clavier globaux », côté fenêtre (fonction `raccourcis`).
//!
//! - L'appli déclare ses raccourcis (`Appli::raccourcis`) ; l'utilisateur les change ou les coupe dans les
//!   Paramètres (`raccourcis` dans `reglages.json`).
//! - Un raccourci déjà pris par un autre programme, ou deux fois dans l'appli, est signalé et laissé de côté : jamais
//!   forcé.
//! - Un appui envoie l'événement `raccourci` (son identifiant) à la fenêtre et appelle le rappel de l'appli
//!   (`Appli::sur_raccourci`), même fenêtre cachée.
//!
//! Les raccourcis sont tenus par un seul fil qui a sa file de messages Windows (`RegisterHotKey`, `WM_HOTKEY`) ; ils
//! disparaissent avec l'appli, rien ne reste dans Windows.

use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager, State, Wry, ipc::Invoke};

use super::Etat;
use crate::raccourcis::{Combinaison, RaccourciDeclare, id_valide};
use crate::{Reglages, journal};

/// Les commandes du module, présentes seulement avec la fonction `raccourcis` (voir `liste.rs`).
pub fn commandes() -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![lire_raccourcis, regler_raccourci]
}

/// Ce que l'appli fait d'un raccourci, en plus de l'événement envoyé à la fenêtre.
pub type Rappel = Arc<dyn Fn(&AppHandle, &str) + Send + Sync>;

/// L'état du module : les raccourcis déclarés, le rappel de l'appli, et le dernier état connu.
pub struct Raccourcis {
    declares: Vec<RaccourciDeclare>,
    rappel: Option<Rappel>,
    etats: Mutex<Vec<EtatRaccourci>>,
}

impl Raccourcis {
    /// Les déclarations à l'identifiant mal formé ou en double sont écartées.
    pub fn new(declares: &[RaccourciDeclare], rappel: Option<Rappel>) -> Self {
        let mut vus = std::collections::HashSet::new();
        Self {
            declares: declares
                .iter()
                .copied()
                .filter(|d| id_valide(d.id) && vus.insert(d.id))
                .collect(),
            rappel,
            etats: Mutex::new(Vec::new()),
        }
    }
}

/// Un raccourci, tel que les Paramètres le montrent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatRaccourci {
    pub id: String,
    pub description: String,
    /// La combinaison choisie, écrite normalement ; vide si le raccourci est coupé.
    pub combinaison: String,
    /// Celle que l'appli propose ; vide si elle n'en propose pas.
    pub par_defaut: String,
    /// Windows l'a accepté : il marche en ce moment.
    pub actif: bool,
    /// Pourquoi il ne marche pas (combinaison illisible, prise ailleurs, en double).
    pub probleme: Option<String>,
}

/// Ce que l'utilisateur veut pour chaque raccourci : la combinaison choisie, sinon celle de l'appli ; `Err` pour une
/// combinaison illisible ou déjà prise par un autre raccourci de l'appli.
fn voulus(
    declares: &[RaccourciDeclare],
    reglages: &Reglages,
) -> Vec<(RaccourciDeclare, Result<Option<Combinaison>, String>)> {
    let mut prises: HashMap<Combinaison, &str> = HashMap::new();
    declares
        .iter()
        .map(|d| {
            let texte = reglages
                .raccourcis
                .get(d.id)
                .map(String::as_str)
                .or(d.par_defaut)
                .unwrap_or("");
            let voulu = if texte.trim().is_empty() {
                Ok(None)
            } else {
                Combinaison::lire(texte)
                    .map_err(|e| e.to_string())
                    .and_then(|c| match prises.get(&c) {
                        Some(autre) => Err(format!("déjà pris par « {autre} »")),
                        None => {
                            prises.insert(c, d.description);
                            Ok(Some(c))
                        }
                    })
            };
            (*d, voulu)
        })
        .collect()
}

/// Inscrit auprès de Windows les raccourcis voulus (au lancement, et après chaque changement), et renvoie leur état.
pub fn appliquer(app: &AppHandle) -> Vec<EtatRaccourci> {
    let Some(module) = app.try_state::<Raccourcis>() else {
        return Vec::new();
    };
    let dossier = app.state::<Etat>().dossier.clone();
    let voulus = voulus(&module.declares, &Reglages::charger(&dossier));
    let a_inscrire: Vec<(i32, String, Combinaison)> = voulus
        .iter()
        .enumerate()
        .filter_map(|(n, (d, v))| match v {
            Ok(Some(c)) => Some((i32::try_from(n).ok()? + 1, d.id.to_owned(), *c)),
            _ => None,
        })
        .collect();
    let issues = fil::inscrire(app, module.rappel.clone(), a_inscrire);
    let etats: Vec<EtatRaccourci> = voulus
        .into_iter()
        .enumerate()
        .map(|(n, (d, voulu))| {
            let numero = i32::try_from(n).unwrap_or(i32::MAX - 1) + 1;
            let (combinaison, actif, probleme) = match voulu {
                Ok(None) => (String::new(), false, None),
                Ok(Some(c)) => match issues.get(&numero) {
                    Some(Ok(())) => (c.to_string(), true, None),
                    Some(Err(e)) => (c.to_string(), false, Some(e.clone())),
                    None => (c.to_string(), false, Some("pas inscrit".to_owned())),
                },
                Err(e) => (
                    Reglages::charger(&dossier)
                        .raccourcis
                        .get(d.id)
                        .cloned()
                        .unwrap_or_else(|| d.par_defaut.unwrap_or("").to_owned()),
                    false,
                    Some(e),
                ),
            };
            EtatRaccourci {
                id: d.id.to_owned(),
                description: d.description.to_owned(),
                combinaison,
                par_defaut: d
                    .par_defaut
                    .and_then(|p| Combinaison::lire(p).ok())
                    .map(|c| c.to_string())
                    .unwrap_or_default(),
                actif,
                probleme,
            }
        })
        .collect();
    for e in etats.iter().filter(|e| e.probleme.is_some()) {
        journal::consigner(
            &dossier,
            "raccourcis",
            &format!(
                "{} ({}) : {}",
                e.description,
                e.combinaison,
                e.probleme.as_deref().unwrap_or("")
            ),
        );
    }
    *module.etats.lock().unwrap_or_else(PoisonError::into_inner) = etats.clone();
    etats
}

/// Les raccourcis de l'appli et leur état.
#[tauri::command(rename = "socle_lire_raccourcis")]
pub fn lire_raccourcis(module: State<'_, Raccourcis>) -> Vec<EtatRaccourci> {
    module
        .etats
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Ce que rend [`regler_raccourci`] : l'état des raccourcis, et les réglages tels qu'écrits (l'interface remplace
/// sa copie, pour ne pas réécrire l'ancien choix plus tard).
#[derive(Debug, Clone, Serialize)]
pub struct Reglage {
    raccourcis: Vec<EtatRaccourci>,
    reglages: Reglages,
}

/// Change un raccourci : une combinaison (`Ctrl+Alt+K`), ou un texte vide pour le couper. Enregistré dans
/// `reglages.json`, puis inscrit auprès de Windows.
#[tauri::command(rename = "socle_regler_raccourci")]
pub fn regler_raccourci(app: AppHandle, id: String, combinaison: String) -> Result<Reglage, String> {
    let module = app.state::<Raccourcis>();
    let declare = module
        .declares
        .iter()
        .find(|d| d.id == id)
        .ok_or_else(|| format!("« {id} » n'est pas un raccourci de l'appli"))?;
    let normale = if combinaison.trim().is_empty() {
        String::new()
    } else {
        Combinaison::lire(&combinaison)
            .map_err(|e| e.to_string())?
            .to_string()
    };
    let dossier = app.state::<Etat>().dossier.clone();
    let mut reglages = Reglages::charger(&dossier);
    reglages.raccourcis.insert(declare.id.to_owned(), normale);
    reglages
        .enregistrer(&dossier)
        .map_err(|e| format!("réglage non enregistré : {e}"))?;
    Ok(Reglage {
        raccourcis: appliquer(&app),
        reglages,
    })
}

/// Le fil qui tient les raccourcis : il a sa file de messages, où Windows dépose `WM_HOTKEY`.
mod fil {
    use super::{Combinaison, Duration, HashMap, Mutex, OnceLock, PoisonError, Rappel, Sender, mpsc};
    use tauri::AppHandle;

    pub type Issues = HashMap<i32, Result<(), String>>;

    pub struct Demande {
        pub liste: Vec<(i32, String, Combinaison)>,
        pub reponse: Sender<Issues>,
    }

    /// Le numéro du fil (pour le réveiller) et l'envoi des demandes.
    static FIL: OnceLock<Option<(u32, Mutex<Sender<Demande>>)>> = OnceLock::new();

    /// Remplace les raccourcis inscrits par `liste` ; rend l'issue de chacun, par numéro.
    pub fn inscrire(
        app: &AppHandle,
        rappel: Option<Rappel>,
        liste: Vec<(i32, String, Combinaison)>,
    ) -> Issues {
        let echec = |texte: &str, liste: &[(i32, String, Combinaison)]| {
            liste
                .iter()
                .map(|(n, _, _)| (*n, Err(texte.to_owned())))
                .collect()
        };
        let Some((numero, envoi)) = FIL.get_or_init(|| systeme::lancer(app.clone(), rappel)) else {
            return echec("raccourcis : Windows seulement", &liste);
        };
        let (reponse, attente) = mpsc::channel();
        let envoye = envoi
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send(Demande {
                liste: liste.clone(),
                reponse,
            })
            .is_ok();
        if !envoye || !systeme::reveiller(*numero) {
            return echec("le fil des raccourcis s'est arrêté", &liste);
        }
        attente
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|_| echec("le fil des raccourcis ne répond pas", &liste))
    }

    #[cfg(windows)]
    mod systeme {
        use std::collections::HashMap;
        use std::sync::Mutex;
        use std::sync::mpsc::{self, Receiver, Sender};

        use tauri::{AppHandle, Emitter};
        use windows::Win32::Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, LPARAM, WPARAM};
        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP, WM_HOTKEY,
        };

        use super::{Demande, Issues};
        use crate::fenetre::FENETRE;
        use crate::fenetre::raccourcis::Rappel;

        /// Lance le fil et attend qu'il ait sa file de messages.
        #[allow(unsafe_code)]
        pub fn lancer(app: AppHandle, rappel: Option<Rappel>) -> Option<(u32, Mutex<Sender<Demande>>)> {
            let (envoi, reception) = mpsc::channel::<Demande>();
            let (pret, attente) = mpsc::channel::<u32>();
            std::thread::spawn(move || {
                let mut message = MSG::default();
                // SAFETY : PeekMessageW crée la file de messages de ce fil ; le message lu n'est pas retiré, et
                // `message` vit pendant l'appel.
                let numero = unsafe {
                    let _ = PeekMessageW(&raw mut message, None, 0, 0, PM_NOREMOVE);
                    GetCurrentThreadId()
                };
                if pret.send(numero).is_ok() {
                    boucler(&app, rappel.as_ref(), &reception);
                }
            });
            let numero = attente.recv().ok()?;
            Some((numero, Mutex::new(envoi)))
        }

        /// Réveille le fil pour qu'il lise les demandes.
        #[allow(unsafe_code)]
        pub fn reveiller(numero: u32) -> bool {
            // SAFETY : un message sans données vers un fil de ce processus, qui a créé sa file de messages.
            unsafe { PostThreadMessageW(numero, WM_APP, WPARAM(0), LPARAM(0)) }.is_ok()
        }

        #[allow(unsafe_code)]
        fn boucler(app: &AppHandle, rappel: Option<&Rappel>, reception: &Receiver<Demande>) {
            let mut inscrits: HashMap<i32, String> = HashMap::new();
            let mut message = MSG::default();
            // SAFETY : la boucle de messages de ce fil ; `message` vit pendant chaque appel. Les raccourcis sont
            // inscrits et retirés sur ce même fil, sans fenêtre (ils arrivent dans sa file).
            unsafe {
                while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
                    if message.message == WM_HOTKEY {
                        let numero = i32::try_from(message.wParam.0).unwrap_or(-1);
                        if let Some(id) = inscrits.get(&numero) {
                            let _ = app.emit_to(FENETRE, "raccourci", id.clone());
                            if let Some(rappel) = rappel {
                                rappel(app, id);
                            }
                        }
                    } else if message.message == WM_APP {
                        while let Ok(demande) = reception.try_recv() {
                            for numero in inscrits.keys() {
                                let _ = UnregisterHotKey(None, *numero);
                            }
                            inscrits.clear();
                            let mut issues: Issues = HashMap::new();
                            for (numero, id, combinaison) in demande.liste {
                                let modificateurs =
                                    HOT_KEY_MODIFIERS(combinaison.modificateurs) | MOD_NOREPEAT;
                                let issue =
                                    match RegisterHotKey(None, numero, modificateurs, combinaison.touche) {
                                        Ok(()) => {
                                            inscrits.insert(numero, id);
                                            Ok(())
                                        }
                                        Err(e)
                                            if e.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult() =>
                                        {
                                            Err("déjà pris par un autre programme".to_owned())
                                        }
                                        Err(e) => Err(format!("refusé par Windows : {e}")),
                                    };
                                issues.insert(numero, issue);
                            }
                            let _ = demande.reponse.send(issues);
                        }
                    }
                }
            }
        }
    }

    #[cfg(not(windows))]
    mod systeme {
        use std::sync::Mutex;
        use std::sync::mpsc::Sender;

        use tauri::AppHandle;

        use super::Demande;
        use crate::fenetre::raccourcis::Rappel;

        pub fn lancer(_app: AppHandle, _rappel: Option<Rappel>) -> Option<(u32, Mutex<Sender<Demande>>)> {
            None
        }

        pub fn reveiller(_numero: u32) -> bool {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DECLARES: [RaccourciDeclare; 3] = [
        RaccourciDeclare {
            id: "capturer",
            description: "Capturer",
            par_defaut: Some("Ctrl+Alt+K"),
        },
        RaccourciDeclare {
            id: "noter",
            description: "Noter",
            par_defaut: None,
        },
        RaccourciDeclare {
            id: "chercher",
            description: "Chercher",
            par_defaut: Some("alt+ctrl+k"),
        },
    ];

    #[test]
    fn choix_par_defaut_coupe_et_doublon() {
        let vus = voulus(&DECLARES, &Reglages::default());
        assert_eq!(vus[0].1, Ok(Combinaison::lire("Ctrl+Alt+K").ok()));
        assert_eq!(vus[1].1, Ok(None));
        assert_eq!(vus[2].1, Err("déjà pris par « Capturer »".to_owned()));
    }

    #[test]
    fn le_choix_de_l_utilisateur_passe_avant() {
        let mut reglages = Reglages::default();
        reglages.raccourcis.insert("capturer".into(), String::new());
        reglages.raccourcis.insert("noter".into(), "Win+N".into());
        let vus = voulus(&DECLARES, &reglages);
        assert_eq!(vus[0].1, Ok(None));
        assert_eq!(vus[1].1.as_ref().unwrap().unwrap().to_string(), "Win+N");
        // Capturer coupé : Chercher garde Ctrl+Alt+K.
        assert!(vus[2].1.as_ref().unwrap().is_some());
    }

    #[test]
    fn les_declarations_douteuses_sont_ecartees() {
        let module = Raccourcis::new(
            &[
                DECLARES[0],
                DECLARES[0],
                RaccourciDeclare {
                    id: "Mauvais Id",
                    description: "x",
                    par_defaut: None,
                },
            ],
            None,
        );
        assert_eq!(module.declares.len(), 1);
    }

    #[test]
    fn le_gestionnaire_suit_la_liste() {
        let source = include_str!("raccourcis.rs");
        let debut = source.find("generate_handler![").unwrap() + "generate_handler![".len();
        let fin = debut + source[debut..].find(']').unwrap();
        let mut gestionnaire: Vec<String> = source[debut..fin]
            .split(',')
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(|c| format!("socle_{c}"))
            .collect();
        let mut liste = super::super::liste::COMMANDES_RACCOURCIS.to_vec();
        gestionnaire.sort_unstable();
        liste.sort_unstable();
        assert_eq!(gestionnaire, liste);
    }
}
