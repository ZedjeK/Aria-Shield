//! Ce que l'icône de notification montre de la protection, et ce que l'appli dit quand elle tombe. L'état vient du
//! processus élevé, relu par la fenêtre ; rien n'est redessiné tant qu'il ne change pas.

use std::sync::{Mutex, MutexGuard, PoisonError};

use aria_coeur::fenetre::{Etat, icone, notifications};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::reprise;

pub const MENU_ACTIVER: &str = "activer-protection";
pub const MENU_DESACTIVER: &str = "desactiver-protection";
pub const MENU_PAUSE: &str = "suspendre-blocage";

/// Ce que la dernière lecture a dit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Vu {
    pub discret: bool,
    pub resolveur: bool,
    pub verrou: bool,
    pub blocage: bool,
}

impl Vu {
    #[must_use]
    pub fn de(etat: &Value) -> Self {
        let oui = |v: Option<&Value>| v.and_then(Value::as_bool).unwrap_or(false);
        Self {
            discret: oui(etat.get("actif")),
            resolveur: oui(etat.get("resolveur")),
            verrou: oui(etat.get("verrou")),
            blocage: oui(etat.get("blocage").and_then(|b| b.get("actif"))),
        }
    }

    /// La ligne « actif » de l'icône, ou rien.
    #[must_use]
    pub fn actif(self) -> Option<&'static str> {
        if self.discret {
            Some("mode Discret actif")
        } else if self.resolveur {
            Some("résolveur en marche")
        } else {
            None
        }
    }

    /// Ce qui demande un regard, ou rien.
    #[must_use]
    pub fn attention(self, verrou_voulu: bool, demarre_avec_windows: bool) -> Option<&'static str> {
        if self.verrou && !self.discret {
            Some("verrou posé, protection pas encore remontée")
        } else if verrou_voulu && !demarre_avec_windows {
            Some("verrou demandé sans démarrage avec Windows")
        } else {
            None
        }
    }
}

#[derive(Default)]
struct Interne {
    vu: Vu,
    /// La protection que l'utilisateur a demandée : sa disparition est un incident.
    attendue: bool,
}

/// L'état de suivi, posé sur l'appli.
#[derive(Default)]
pub struct Suivi(Mutex<Interne>);

impl Suivi {
    fn lire(&self) -> MutexGuard<'_, Interne> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Une demande de l'utilisateur : `oui` quand il active, non quand il arrête.
    pub fn attendre(&self, oui: bool) {
        self.lire().attendue = oui;
    }

    /// La protection est-elle en place, d'après la dernière lecture ?
    #[must_use]
    pub fn protege(&self) -> bool {
        let interne = self.lire();
        interne.vu.discret || interne.vu.resolveur
    }

    /// Retient la lecture. Rend vrai pour un changement, et un second vrai quand une protection attendue a disparu.
    fn retenir(&self, vu: Vu) -> (bool, bool) {
        let mut interne = self.lire();
        let change = interne.vu != vu;
        let perdue = interne.attendue && vu.actif().is_none() && interne.vu.actif().is_some();
        if perdue {
            interne.attendue = false;
        }
        interne.vu = vu;
        (change, perdue)
    }
}

/// Reporte une lecture de l'état sur l'icône, et prévient d'une protection tombée.
pub fn noter(app: &AppHandle, etat: &Value) {
    let Some(suivi) = app.try_state::<Suivi>() else {
        return;
    };
    let vu = Vu::de(etat);
    let (change, perdue) = suivi.retenir(vu);
    if perdue {
        // Un échec est noté au journal par le socle.
        let _ = notifications::notifier(
            app,
            "Protection coupée",
            "La protection s'est arrêtée sans que tu l'aies demandé. Ouvre Aria Shield pour la remettre.",
        );
    }
    if !change {
        return;
    }
    let verrou_voulu = reprise::lire(&app.state::<Etat>().dossier).verrou_demarrage;
    let attention = vu.attention(verrou_voulu, aria_coeur::demarrage::windows::est_inscrit());
    icone::changer(app, |montre| {
        montre.actif = vu.actif().map(str::to_owned);
        montre.attention = attention.map(str::to_owned);
    });
    icone::activer_entree(app, MENU_ACTIVER, !vu.discret);
    icone::activer_entree(app, MENU_DESACTIVER, vu.actif().is_some());
    icone::activer_entree(app, MENU_PAUSE, vu.resolveur && vu.blocage);
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn l_etat_lu_dit_ce_que_l_icone_montre() {
        let vu = Vu::de(&json!({ "actif": true, "resolveur": true, "blocage": { "actif": true } }));
        assert_eq!(vu.actif(), Some("mode Discret actif"));
        assert!(vu.blocage && !vu.verrou);
        assert_eq!(
            Vu::de(&json!({ "resolveur": true })).actif(),
            Some("résolveur en marche")
        );
        assert_eq!(Vu::de(&Value::Null).actif(), None);
        let verrouille = Vu::de(&json!({ "verrou": true }));
        assert!(verrouille.attention(true, true).is_some());
        assert!(Vu::default().attention(true, false).is_some());
        assert!(Vu::default().attention(false, false).is_none());
    }

    #[test]
    fn seule_une_protection_attendue_qui_disparait_est_un_incident() {
        let suivi = Suivi::default();
        let active = Vu {
            discret: true,
            ..Vu::default()
        };
        suivi.attendre(true);
        assert_eq!(suivi.retenir(Vu::default()), (false, false), "pas encore montée");
        assert_eq!(suivi.retenir(active), (true, false));
        assert!(suivi.protege());
        assert_eq!(suivi.retenir(Vu::default()), (true, true));
        assert_eq!(suivi.retenir(Vu::default()), (false, false), "une seule fois");
        suivi.attendre(true);
        suivi.retenir(active);
        suivi.attendre(false);
        assert_eq!(suivi.retenir(Vu::default()), (true, false), "arrêt demandé");
    }
}
