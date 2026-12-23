//! La résolution locale d'un bloc : Unbound, le DNS de Windows qui pointe dessus, et le blocage des pubs. La laisser
//! tomber rend à Windows son DNS d'origine, puis arrête Unbound.

use std::net::IpAddr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::demande::Blocage;
use crate::bascule::surveillance::Surveillance;
use crate::bascule::windows::Windows;
use crate::bascule::{BOUCLE_V4, BOUCLE_V6, Bascule};
use crate::blocage::compteur::{Compteur, JOURNAL_MAX};
use crate::blocage::{self, Magasin};
use crate::resolveur::{self, Essai, Moteur, dossier};

const PHOTO: &str = "dns-origine.json";
/// Le nom que seul notre Unbound connaît : si Windows le résout, il passe bien par lui.
const MARQUEUR: &str = "check.aria-shield.test:53";
const ADRESSE_DU_MARQUEUR: &str = "192.0.2.53";

/// La boucle locale, où répond le résolveur.
pub fn adresses(ipv6: bool) -> Vec<IpAddr> {
    let mut adresses: Vec<IpAddr> = BOUCLE_V4.parse().into_iter().collect();
    if ipv6 {
        adresses.extend(BOUCLE_V6.parse::<IpAddr>());
    }
    adresses
}

pub struct Resolution {
    // L'ordre des champs est l'ordre du retrait : plus d'abonnement, puis le DNS d'origine, puis Unbound s'arrête.
    _surveillance: Surveillance,
    bascule: BasculeRendue,
    moteur: Moteur,
    magasin: Magasin,
    compteur: Compteur,
    blocage: Blocage,
    suspendu_jusqua: Option<Instant>,
}

/// La bascule qui rend le DNS d'origine en tombant.
struct BasculeRendue(Bascule<Windows>);

impl Drop for BasculeRendue {
    fn drop(&mut self) {
        // Un échec garde la photo sur le disque : « Tout restaurer » ou le prochain démarrage la rejouent.
        let _ = self.0.restaurer();
    }
}

fn bascule() -> Result<Bascule<Windows>, String> {
    Ok(Bascule::new(Windows, dossier::preparer()?.join(PHOTO)))
}

/// Rend son DNS à un Windows resté sur la boucle après un arrêt brutal, le nôtre ou celui de la 0.12.
pub fn reprendre_reste() -> Result<(), String> {
    bascule()?.reprendre_reste()?;
    match crate::ancienne::photo_du_dns() {
        Some((chemin, photo)) => Bascule::new(Windows, chemin).rendre(photo),
        None => Ok(()),
    }
}

/// Télécharge la liste si le blocage la demande, sans résolveur en marche.
pub fn preparer_la_liste(blocage: &Blocage, forcer: bool) -> Result<(), String> {
    if !blocage.actif {
        return Ok(());
    }
    let magasin = Magasin::new(&dossier::preparer()?);
    appliquer_la_liste(&magasin, blocage, forcer)
}

/// Télécharge la liste si elle manque, a vieilli ou change ; sinon refait ses règles avec les exceptions du jour.
fn appliquer_la_liste(magasin: &Magasin, blocage: &Blocage, forcer: bool) -> Result<(), String> {
    let permis = blocage::exceptions(&blocage.exceptions);
    if forcer || magasin.perimee(blocage.liste) {
        let mis = magasin.mettre_a_jour(blocage.liste, &permis, blocage::telecharger);
        return match mis {
            Ok(_) => Ok(()),
            // Une liste d'avant, de la même source, vaut mieux que rien.
            Err(e) if !forcer && magasin.infos().is_some_and(|i| i.liste == blocage.liste) => {
                magasin.refaire(&permis).map(drop).map_err(|_| e)
            }
            Err(e) => Err(e),
        };
    }
    magasin.refaire(&permis).map(drop)
}

/// Les deux tests du résolveur, plus celui du chemin de Windows.
pub fn essayer() -> Value {
    let Essai {
        resolution,
        dnssec,
        detail,
    } = resolveur::essayer();
    json!({
        "resolution": resolution,
        "dnssec": dnssec,
        "windows": windows_passe_par_nous(),
        "detail": detail,
    })
}

fn windows_passe_par_nous() -> bool {
    std::net::ToSocketAddrs::to_socket_addrs(MARQUEUR)
        .is_ok_and(|mut a| a.any(|a| a.ip().to_string() == ADRESSE_DU_MARQUEUR))
}

impl Resolution {
    /// Démarre Unbound, avec la liste si le blocage est demandé, puis bascule le DNS de Windows.
    ///
    /// # Errors
    /// Unbound ne démarre pas ou Windows refuse la bascule : rien ne reste changé.
    pub fn demarrer(blocage: &Blocage) -> Result<Self, String> {
        let dossier = dossier::preparer()?;
        reprendre_reste()?;
        let mut bascule = bascule()?;
        let magasin = Magasin::new(&dossier);
        let mut blocage = blocage.clone();
        // Sans liste, la protection démarre quand même, sans blocage : il se redemande depuis sa page.
        if blocage.actif && appliquer_la_liste(&magasin, &blocage, false).is_err() {
            blocage.actif = false;
        }
        let moteur = match Moteur::demarrer(regles(&magasin, &blocage)) {
            Ok(moteur) => moteur,
            // Une liste qu'Unbound refuse ne doit pas priver de résolveur.
            Err(e) if blocage.actif => {
                blocage.actif = false;
                Moteur::demarrer(None).map_err(|_| e)?
            }
            Err(e) => return Err(e),
        };
        bascule.activer(moteur.ipv6)?;
        let bascule = BasculeRendue(bascule);
        let surveillance = Surveillance::demarrer(realigner)?;
        Ok(Self {
            _surveillance: surveillance,
            bascule,
            moteur,
            magasin,
            compteur: Compteur::new(&dossier.join("unbound.log")),
            blocage,
            suspendu_jusqua: None,
        })
    }

    /// Les serveurs DNS que le tunnel doit annoncer.
    pub fn adresses(&self) -> Vec<IpAddr> {
        adresses(self.moteur.ipv6)
    }

    fn recharger(&mut self) -> Result<(), String> {
        let avec = self.blocage.actif && self.suspendu_jusqua.is_none();
        let regles = avec.then(|| self.magasin.regles()).flatten();
        match self.moteur.recharger(regles) {
            Ok(()) => Ok(()),
            Err(e) => {
                self.blocage.actif = false;
                self.moteur.recharger(None)?;
                Err(format!("Unbound a refusé la liste, le blocage est coupé : {e}"))
            }
        }
    }

    /// Change de liste, d'exceptions, ou coupe le blocage.
    pub fn regler(&mut self, blocage: &Blocage, forcer: bool) -> Result<(), String> {
        if *blocage == self.blocage && !forcer {
            return Ok(());
        }
        if blocage.actif {
            appliquer_la_liste(&self.magasin, blocage, forcer)?;
        }
        self.blocage = blocage.clone();
        self.suspendu_jusqua = None;
        self.recharger()
    }

    /// Coupe le blocage `minutes` minutes ; zéro le reprend.
    pub fn suspendre(&mut self, minutes: u64) -> Result<(), String> {
        if !self.blocage.actif {
            return Err("le blocage des pubs est désactivé".to_owned());
        }
        self.suspendu_jusqua = (minutes > 0).then(|| Instant::now() + Duration::from_secs(minutes * 60));
        self.recharger()
    }

    pub fn realigner(&mut self) {
        let _ = self.bascule.0.realigner();
    }

    /// Ce qui se fait toutes les deux secondes.
    ///
    /// # Errors
    /// Unbound ne tient plus.
    pub fn veiller(&mut self) -> Result<(), String> {
        self.moteur.surveiller()?;
        let taille = self.compteur.relever();
        let fin_de_pause = self.suspendu_jusqua.is_some_and(|fin| Instant::now() >= fin);
        if fin_de_pause {
            self.suspendu_jusqua = None;
        }
        if fin_de_pause || taille > JOURNAL_MAX {
            self.recharger()?;
        }
        Ok(())
    }

    /// Le blocage tel que la page le montre.
    pub fn blocage(&self) -> Value {
        let infos = self.magasin.infos();
        json!({
            "actif": self.blocage.actif,
            "suspendu": self.suspendu_jusqua.map(|fin| fin.saturating_duration_since(Instant::now()).as_secs()),
            "domaines": infos.as_ref().map(|i| i.domaines),
            "maj": infos.as_ref().map(|i| i.maj),
            "bloquees": self.compteur.total,
            "classement": self.compteur.classement(10),
        })
    }
}

/// Le fichier à inclure dans la configuration d'Unbound, quand le blocage est actif.
fn regles(magasin: &Magasin, blocage: &Blocage) -> Option<PathBuf> {
    blocage.actif.then(|| magasin.regles()).flatten()
}

/// Appelée après un changement de cartes.
fn realigner() {
    super::realigner_la_bascule();
}
