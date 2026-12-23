//! La protection, dans le processus élevé : le résolveur et la bascule du DNS, puis le tunnel et le kill switch,
//! ouverts d'un bloc et retirés ensemble. Les demandes viennent de l'interface, qui n'est pas de confiance : chaque
//! champ repasse par sa validation. Rien ne s'écrit au journal d'ici, et aucune erreur ne recopie une valeur reçue.

pub mod demande;
#[cfg(test)]
mod essais;
mod resolution;

use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use aria_coeur::canal::Client;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};
use windows::core::GUID;

use crate::coupe_circuit::{CoupeCircuit, verrou};
use crate::resolveur;
use crate::tunnel::wgnt::{Carte, Pilote};
use crate::tunnel::{GUID_CARTE, NOM_CARTE, reseau};
use demande::{Blocage, Demande, Prete};
use resolution::Resolution;

pub const ACTIVER: &str = "activer-discret";
pub const ARRETER: &str = "arreter-discret";
pub const BASCULER: &str = "basculer-profil";
pub const TESTER: &str = "tester-profil";
pub const LIRE_ETAT: &str = "lire-etat";
pub const DEMARRER_RESOLVEUR: &str = "activer-resolveur";
pub const ARRETER_RESOLVEUR: &str = "arreter-resolveur";
pub const REGLER_BLOCAGE: &str = "regler-blocage";
pub const SUSPENDRE_BLOCAGE: &str = "suspendre-blocage";
pub const TESTER_RESOLVEUR: &str = "tester-resolveur";
pub const REGLER_VERROU: &str = "regler-verrou";

/// L'attente d'une poignée de main à l'activation et à la bascule.
const ATTENTE_ACTIVATION: Duration = Duration::from_secs(15);
/// L'attente du test de connexion.
const ATTENTE_ESSAI: Duration = Duration::from_secs(10);
/// Le rythme de la veille : Unbound tombé, fin d'une pause, journal trop gros.
const VEILLE: Duration = Duration::from_secs(2);
/// La carte du test : à part de celle du tunnel, pour ne jamais la remplacer.
const NOM_ESSAI: &str = "Aria-Essai";
const GUID_ESSAI: GUID = GUID::from_values(
    0x4152_4941,
    0x5348,
    0x4c44,
    [0x8a, 0x1e, 0x57, 0x0c, 0x3d, 0x62, 0x91, 0x05],
);
const SANS_REPONSE: &str = "le serveur n'a pas répondu : vérifie le profil, ou réessaie avec un autre réseau";
const VERROU_PAR_ADRESSE: &str = "sous le verrou au démarrage, le serveur du profil doit être une adresse IP : un nom ne se résoudrait pas";

/// Le tunnel ouvert et ce qu'il faut pour y revenir après une bascule manquée.
struct Tunnel {
    // L'ordre des champs est l'ordre du retrait : le kill switch tombe avant la carte.
    coupe_circuit: CoupeCircuit,
    carte: Carte<'static>,
    profil: Prete,
}

/// Ce qui est posé en ce moment.
#[derive(Default)]
struct Pose {
    tunnel: Option<Tunnel>,
    resolution: Option<Resolution>,
}

static PILOTE: OnceLock<Pilote> = OnceLock::new();
static POSE: Mutex<Pose> = Mutex::new(Pose {
    tunnel: None,
    resolution: None,
});

fn pose() -> MutexGuard<'static, Pose> {
    POSE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn pilote() -> Result<&'static Pilote, String> {
    if let Some(pilote) = PILOTE.get() {
        return Ok(pilote);
    }
    let charge = Pilote::charger_livree()?;
    Ok(PILOTE.get_or_init(|| charge))
}

fn retirer_le_pilote() {
    if let Some(pilote) = PILOTE.get() {
        pilote.retirer();
    }
}

/// Attend la première poignée de main avec le serveur.
fn attendre_poignee(carte: &Carte<'_>, attente: Duration) -> Result<(), String> {
    let limite = Instant::now() + attente;
    loop {
        if carte.etat()?.poignee_de_main.is_some() {
            return Ok(());
        }
        if Instant::now() >= limite {
            return Err(SANS_REPONSE.to_owned());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// Ouvre le tunnel puis pose le kill switch ; au premier échec, tout ce qui a été fait tombe.
fn ouvrir(profil: Prete, sous_verrou: bool) -> Result<Tunnel, String> {
    let carte = pilote()?.creer_carte(NOM_CARTE, &GUID_CARTE)?;
    carte.configurer(&profil.configuration)?;
    reseau::appliquer(carte.luid(), GUID_CARTE, &profil.reglage)?;
    carte.monter(true)?;
    let coupe_circuit = CoupeCircuit::activer(carte.luid(), sous_verrou)?;
    attendre_poignee(&carte, ATTENTE_ACTIVATION)?;
    Ok(Tunnel {
        coupe_circuit,
        carte,
        profil,
    })
}

/// Donne à la carte ouverte le serveur et les adresses de `profil`. Le kill switch reste posé tout du long.
fn regler(carte: &Carte<'_>, avant: &Prete, profil: &Prete) -> Result<(), String> {
    carte.configurer(&profil.configuration)?;
    reseau::retirer_adresses(carte.luid(), &avant.reglage.adresses);
    reseau::appliquer(carte.luid(), GUID_CARTE, &profil.reglage)?;
    attendre_poignee(carte, ATTENTE_ACTIVATION)
}

/// Veille sur la résolution tant qu'elle est là : relance Unbound, finit une pause, et rend son DNS à Windows si
/// Unbound ne tient plus.
fn veiller() {
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(VEILLE);
            let mut pose = pose();
            let Some(resolution) = pose.resolution.as_mut() else {
                return;
            };
            if resolution.veiller().is_err() {
                // Plus de résolveur : sans DNS d'origine, le PC serait coupé. Le tunnel et son kill switch restent.
                pose.resolution = None;
                return;
            }
        }
    });
}

/// Démarre la résolution si elle ne tourne pas. Rend vrai quand c'est cet appel qui l'a démarrée.
fn avec_resolution(pose: &mut Pose, blocage: &Blocage) -> Result<bool, String> {
    if let Some(resolution) = pose.resolution.as_mut() {
        resolution.regler(blocage, false)?;
        return Ok(false);
    }
    pose.resolution = Some(Resolution::demarrer(blocage)?);
    veiller();
    Ok(true)
}

pub fn activer_eleve(_client: &Client, demande: &Value) -> Result<Value, String> {
    let (profil, blocage, avec_verrou) = demande::activation(demande)?;
    let mut profil = profil.preparer()?;
    if avec_verrou && !profil.par_adresse {
        return Err(VERROU_PAR_ADRESSE.to_owned());
    }
    let mut pose = pose();
    if pose.tunnel.is_some() {
        return Err("la protection est déjà active".to_owned());
    }
    let ipv6 = pose
        .resolution
        .as_ref()
        .map_or_else(resolveur::ipv6_disponible, |r| r.adresses().len() > 1);
    profil.reglage.dns = resolution::adresses(ipv6);
    // Le tunnel d'abord : le résolveur démarre ensuite à travers lui, et rien ne sort en clair entre les deux.
    let tunnel = ouvrir(profil, avec_verrou).inspect_err(|_| retirer_le_pilote())?;
    let pret = avec_resolution(&mut pose, &blocage)
        .map(drop)
        .and_then(|()| if avec_verrou { verrou::poser() } else { Ok(()) });
    if let Err(e) = pret {
        drop(tunnel);
        retirer_le_pilote();
        pose.resolution = None;
        return Err(e);
    }
    pose.tunnel = Some(tunnel);
    Ok(Value::Null)
}

/// Après un changement de cartes réseau : la bascule se refait là où il faut.
fn realigner_la_bascule() {
    if let Some(resolution) = pose().resolution.as_mut() {
        resolution.realigner();
    }
}

/// Retire tout : kill switch, carte, pilote, puis le DNS revient et le résolveur s'arrête.
pub fn arreter() {
    // Le verrou part avec la protection qu'on retire ; l'erreur ne doit pas empêcher le reste.
    let _ = verrou::retirer();
    lacher();
}

/// Quand l'interface disparaît : tout est retiré, sauf à la fin de la session Windows, où le verrou reste pour
/// protéger le prochain démarrage.
#[allow(unsafe_code)]
pub fn a_l_arret() {
    // SAFETY : lecture d'un indicateur du système.
    if unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } == 0 {
        arreter();
    } else {
        lacher();
    }
}

/// Ce qui ne survit de toute façon pas au processus : tunnel, kill switch, bascule et résolveur.
fn lacher() {
    let mut pose = pose();
    let tunnel = pose.tunnel.take();
    let ouvert = tunnel.is_some();
    drop(tunnel);
    if ouvert {
        retirer_le_pilote();
    }
    pose.resolution = None;
}

pub fn arreter_eleve(_client: &Client, _demande: &Value) -> Result<Value, String> {
    arreter();
    verrou::retirer()?;
    // Un DNS resté d'un arrêt brutal revient aussi par ce bouton.
    resolution::reprendre_reste()?;
    Ok(Value::Null)
}

pub fn basculer_eleve(_client: &Client, demande: &Value) -> Result<Value, String> {
    let mut profil = Demande::lire(demande)?.preparer()?;
    if !profil.par_adresse && verrou::pose()? {
        return Err(VERROU_PAR_ADRESSE.to_owned());
    }
    let mut pose = pose();
    profil.reglage.dns = pose
        .resolution
        .as_ref()
        .map(Resolution::adresses)
        .unwrap_or_default();
    let Some(ouvert) = pose.tunnel.as_mut() else {
        return Err("aucune protection active à basculer".to_owned());
    };
    match regler(&ouvert.carte, &ouvert.profil, &profil) {
        Ok(()) => {
            ouvert.profil = profil;
            Ok(Value::Null)
        }
        Err(e) => {
            // Retour au profil d'avant : le kill switch n'a pas bougé, rien n'est passé hors du tunnel.
            match regler(&ouvert.carte, &profil, &ouvert.profil) {
                Ok(()) => Err(format!("{e} ; le profil d'avant est rétabli")),
                Err(retour) => Err(format!(
                    "{e} ; le profil d'avant ne répond pas non plus ({retour}) : la protection reste posée"
                )),
            }
        }
    }
}

/// Ouvre une carte sans route ni kill switch, et attend que le serveur réponde.
fn essayer(mut profil: Prete) -> Result<(), String> {
    // Un entretien d'une seconde : la carte appelle le serveur d'elle-même, sans trafic à faire passer.
    profil.configuration.serveur.entretien = 1;
    let pilote = pilote()?;
    let resultat = pilote.creer_carte(NOM_ESSAI, &GUID_ESSAI).and_then(|carte| {
        carte.configurer(&profil.configuration)?;
        carte.monter(true)?;
        attendre_poignee(&carte, ATTENTE_ESSAI)
    });
    pilote.retirer();
    resultat
}

pub fn tester_eleve(_client: &Client, demande: &Value) -> Result<Value, String> {
    let profil = Demande::lire(demande)?.preparer()?;
    let pose = pose();
    if pose.tunnel.is_some() {
        return Err("coupe la protection avant de tester un profil".to_owned());
    }
    essayer(profil)?;
    Ok(Value::Null)
}

pub fn demarrer_resolveur_eleve(_client: &Client, demande: &Value) -> Result<Value, String> {
    let blocage = Blocage::lire(demande)?;
    avec_resolution(&mut pose(), &blocage)?;
    Ok(Value::Null)
}

pub fn arreter_resolveur_eleve(_client: &Client, _demande: &Value) -> Result<Value, String> {
    let mut pose = pose();
    if pose.tunnel.is_some() {
        return Err("le résolveur fait partie de la protection : désactive-la depuis l'Accueil".to_owned());
    }
    pose.resolution = None;
    resolution::reprendre_reste()?;
    Ok(Value::Null)
}

pub fn regler_blocage_eleve(_client: &Client, demande: &Value) -> Result<Value, String> {
    let (blocage, forcer) = demande::reglage_blocage(demande)?;
    let mut pose = pose();
    match pose.resolution.as_mut() {
        Some(resolution) => resolution.regler(&blocage, forcer)?,
        None => resolution::preparer_la_liste(&blocage, forcer)?,
    }
    Ok(Value::Null)
}

pub fn suspendre_blocage_eleve(_client: &Client, demande: &Value) -> Result<Value, String> {
    let minutes = demande::minutes(demande)?;
    let mut pose = pose();
    let resolution = pose
        .resolution
        .as_mut()
        .ok_or_else(|| "le résolveur est arrêté".to_owned())?;
    resolution.suspendre(minutes)?;
    Ok(Value::Null)
}

pub fn tester_resolveur_eleve(_client: &Client, _demande: &Value) -> Result<Value, String> {
    let pose = pose();
    if pose.resolution.is_none() {
        return Err("démarre d'abord le résolveur".to_owned());
    }
    drop(pose);
    serde_json::to_value(resolution::essayer()).map_err(|_| "résultat illisible".to_owned())
}

/// Pose ou retire le verrou sans couper la protection.
pub fn regler_verrou_eleve(_client: &Client, demande: &Value) -> Result<Value, String> {
    let oui = demande::oui(demande)?;
    if !oui {
        verrou::retirer()?;
        return Ok(Value::Null);
    }
    let mut pose = pose();
    let Some(ouvert) = pose.tunnel.as_mut() else {
        // Sans protection, rien à poser : l'activation le fera.
        return Ok(Value::Null);
    };
    if !ouvert.profil.par_adresse {
        return Err(VERROU_PAR_ADRESSE.to_owned());
    }
    // Le nouveau kill switch, dont le tunnel passe outre le verrou, est posé avant que l'ancien ne tombe.
    ouvert.coupe_circuit = CoupeCircuit::activer(ouvert.carte.luid(), true)?;
    verrou::poser()?;
    Ok(Value::Null)
}

pub fn lire_etat_eleve(_client: &Client, _demande: &Value) -> Result<Value, String> {
    let pose = pose();
    let mut etat = json!({ "actif": false, "resolveur": false, "verrou": verrou::pose().unwrap_or(false) });
    if let Some(ouvert) = pose.tunnel.as_ref() {
        let lu = ouvert.carte.etat()?;
        etat["actif"] = json!(true);
        etat["poigneeDeMain"] = json!(lu.poignee_de_main.map(|d| d.as_secs()));
        etat["recus"] = json!(lu.recus);
        etat["envoyes"] = json!(lu.envoyes);
    }
    if let Some(resolution) = pose.resolution.as_ref() {
        etat["resolveur"] = json!(true);
        etat["blocage"] = resolution.blocage();
    }
    Ok(etat)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_noms_des_operations_sont_ceux_que_le_canal_accepte() {
        for nom in [
            ACTIVER,
            ARRETER,
            BASCULER,
            TESTER,
            LIRE_ETAT,
            DEMARRER_RESOLVEUR,
            ARRETER_RESOLVEUR,
            REGLER_BLOCAGE,
            SUSPENDRE_BLOCAGE,
            TESTER_RESOLVEUR,
            REGLER_VERROU,
        ] {
            assert!(aria_coeur::droits::nom_valide(nom), "{nom}");
        }
    }

    #[test]
    fn sans_protection_l_etat_le_dit_et_la_bascule_est_refusee() {
        let client = Client { sid: String::new() };
        assert_eq!(
            lire_etat_eleve(&client, &Value::Null).unwrap(),
            json!({ "actif": false, "resolveur": false, "verrou": false })
        );
        assert!(
            basculer_eleve(&client, &demande::exemple())
                .unwrap_err()
                .contains("aucune protection")
        );
        assert!(
            tester_resolveur_eleve(&client, &Value::Null)
                .unwrap_err()
                .contains("résolveur")
        );
    }
}
