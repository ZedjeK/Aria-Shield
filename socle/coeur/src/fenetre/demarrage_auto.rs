//! « Démarrer avec Windows », côté appli : l'état relu à chaque fois (registre, ou planificateur de tâches pour une
//! appli élevée en permanence), et la case des réglages et du menu de l'icône. Seulement pour une appli qui sert en
//! arrière-plan (`identite::en_fond()`).

use crate::{identite, journal};
use tauri::{AppHandle, Emitter, State};

use super::Etat;
use super::icone::MENU;

/// Windows lancera-t-il l'appli à l'ouverture de session ?
pub fn est_actif(dossier: &crate::Dossier) -> bool {
    if !identite::en_fond() {
        return false;
    }
    #[cfg(all(windows, feature = "droits"))]
    if let Some(reserve) = dossier.reserve() {
        // L'interface démarre par `Run`, comme toute appli ; le processus élevé, par sa tâche s'il y en a un.
        let exe = reserve.join(crate::installation::nom_exe());
        return crate::demarrage::windows::est_inscrit()
            && (!super::droits::a_des_permanentes()
                || crate::demarrage::tache::windows::est_inscrite(crate::demarrage::nom_valeur(), &exe));
    }
    #[cfg(windows)]
    {
        let _ = dossier;
        crate::demarrage::windows::est_inscrit()
    }
    #[cfg(not(windows))]
    {
        let _ = dossier;
        false
    }
}

/// Au lancement de l'exe installé : l'entrée de l'appli qui lance un autre exe (la copie d'avant l'installation,
/// l'ancienne version d'une refonte) lance désormais celui-ci. Le changement est noté au journal.
pub fn suivre(dossier: &crate::Dossier, exe: &std::path::Path) {
    if !identite::en_fond() {
        return;
    }
    #[cfg(windows)]
    {
        let bilan = match crate::demarrage::windows::suivre(exe) {
            Ok(None) => return,
            Ok(Some(avant)) => {
                format!("l'entrée lançait un autre exe ({avant}) : elle lance maintenant celui-ci")
            }
            Err(e) => format!("l'entrée lance un autre exe et n'a pas pu être reprise : {e}"),
        };
        journal::consigner(dossier, "démarrage auto", &bilan);
    }
    #[cfg(not(windows))]
    {
        let _ = (dossier, exe);
    }
}

/// La tâche élevée vise l'exe installé, et lui seul : jamais une copie lancée d'ailleurs.
#[cfg(all(windows, feature = "droits"))]
fn regler_tache(dossier: &crate::Dossier, reserve: &std::path::Path, actif: bool) -> Result<(), String> {
    use crate::demarrage::{nom_valeur, tache::windows as tache};
    if !actif {
        return tache::oublier(nom_valeur())
            .map(|_| ())
            .map_err(|e| e.to_string());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if !exe
        .parent()
        .is_some_and(|d| crate::installation::meme_dossier(d, reserve))
    {
        return Err("installe d'abord l'appli".to_owned());
    }
    if let Some(raison) = super::non_reservee(dossier) {
        return Err(raison);
    }
    let sid = crate::canal::windows::decrire(std::process::id())
        .map_err(|e| format!("compte illisible : {e}"))?
        .sid;
    let arguments = format!("{} {sid}", crate::canal::ARGUMENT_PROCESSUS);
    tache::inscrire(nom_valeur(), &exe, reserve, &arguments).map_err(|e| e.to_string())
}

/// Dans la copie élevée : pose ou retire la tâche qui lance le processus élevé. La demande ne porte qu'un oui ou non.
#[cfg(all(windows, feature = "droits"))]
pub(super) fn tache_eleve(demande: &serde_json::Value) -> Result<serde_json::Value, String> {
    let actif = demande
        .get("actif")
        .and_then(serde_json::Value::as_bool)
        .ok_or_else(|| "demande illisible".to_owned())?;
    let dossier = super::reserver(crate::Dossier::du_profil().map_err(|e| e.to_string())?)?;
    let reserve = dossier
        .reserve()
        .ok_or_else(|| "cette appli n'a pas de dossier réservé".to_owned())?;
    regler_tache(&dossier, reserve, actif)?;
    Ok(serde_json::Value::Null)
}

#[cfg(all(not(windows), feature = "droits"))]
pub(super) fn tache_eleve(_demande: &serde_json::Value) -> Result<serde_json::Value, String> {
    Err("Windows seulement".to_owned())
}

fn inscrire(dossier: &crate::Dossier, actif: bool) -> Result<(), String> {
    if !identite::en_fond() {
        return Err("cette appli ne démarre pas avec Windows".to_owned());
    }
    #[cfg(all(windows, feature = "droits"))]
    if let Some(reserve) = dossier.reserve() {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        // `Run` lance l'exe en cours : seul celui du dossier réservé y entre.
        if actif
            && !exe
                .parent()
                .is_some_and(|d| crate::installation::meme_dossier(d, reserve))
        {
            return Err("installe d'abord l'appli".to_owned());
        }
        if super::droits::a_des_permanentes() {
            if super::installation::est_eleve() {
                regler_tache(dossier, reserve, actif)?;
            } else {
                super::droits::lancer_la_copie(
                    dossier,
                    super::droits::TACHE,
                    &serde_json::json!({ "actif": actif }),
                )?;
            }
        }
    }
    let _ = dossier;
    #[cfg(windows)]
    {
        use crate::demarrage::windows;
        let resultat = if actif {
            std::env::current_exe().and_then(|exe| windows::inscrire(&exe))
        } else {
            windows::desinscrire()
        };
        resultat.map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = actif;
        Err("Windows seulement".to_owned())
    }
}

#[tauri::command(rename = "socle_lire_demarrage_auto")]
pub fn lire_demarrage_auto(etat: State<'_, Etat>) -> bool {
    est_actif(&etat.dossier)
}

/// Coche ou décoche « Démarrer avec Windows », et renvoie l'état relu ensuite.
#[tauri::command(rename = "socle_regler_demarrage_auto")]
pub fn regler_demarrage_auto(app: AppHandle, etat: State<'_, Etat>, actif: bool) -> Result<bool, String> {
    inscrire(&etat.dossier, actif)
        .map_err(|e| format!("le démarrage avec Windows n'a pas pu être changé : {e}"))?;
    let bilan = if actif {
        "démarrage avec Windows activé"
    } else {
        "démarrage avec Windows désactivé"
    };
    journal::consigner(&etat.dossier, "démarrage auto", bilan);
    // L'alerte « ne démarrera pas avec Windows » suit la case, pour une appli qui attend de démarrer avec lui.
    super::icone::relire_demarrage(&app);
    let _ = app.emit_to(MENU, "etat-icone", ());
    Ok(est_actif(&etat.dossier))
}
