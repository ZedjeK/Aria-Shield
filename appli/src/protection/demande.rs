//! Ce que l'interface envoie pour ouvrir un tunnel, et sa revalidation du côté élevé, par les mêmes règles que le
//! formulaire des profils. Aucune erreur ne recopie une valeur.

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::blocage::{self, Liste};
use crate::profils::saisie::Saisie;
use crate::tunnel::reseau::Reglage;
use crate::tunnel::wgnt::{Configuration, Serveur};

/// Un profil avec ses clés, le temps d'un passage d'un processus à l'autre. Ni `Debug` ni affichage.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Demande {
    pub cle_privee: String,
    pub cle_partagee: Option<String>,
    pub cle_publique: String,
    pub serveur: String,
    pub adresses: Vec<String>,
    pub entretien: u16,
}

/// Une demande acceptée, prête pour le pilote et pour Windows.
pub struct Prete {
    pub configuration: Configuration,
    pub reglage: Reglage,
    /// Le serveur est donné par son adresse : sous le verrou, un nom ne se résoudrait pas.
    pub par_adresse: bool,
}

fn refusee() -> String {
    "profil refusé : enregistre-le de nouveau, puis réessaie".to_owned()
}

fn cle(texte: &str) -> Result<[u8; 32], String> {
    BASE64_STANDARD
        .decode(texte)
        .ok()
        .and_then(|o| o.try_into().ok())
        .ok_or_else(refusee)
}

/// L'adresse du serveur : un nom est résolu maintenant, avant que le kill switch ne ferme le DNS de Windows.
/// L'IPv4 passe devant.
fn resoudre(serveur: &str) -> Result<SocketAddr, String> {
    let adresses: Vec<SocketAddr> = serveur
        .to_socket_addrs()
        .map_err(|_| "le nom du serveur ne se résout pas : vérifie ta connexion".to_owned())?
        .collect();
    adresses
        .iter()
        .find(|a| a.is_ipv4())
        .or_else(|| adresses.first())
        .copied()
        .ok_or_else(refusee)
}

impl Demande {
    /// Lit la demande : des champs connus, et eux seuls.
    ///
    /// # Errors
    /// La demande n'a pas la forme attendue.
    pub fn lire(valeur: &Value) -> Result<Self, String> {
        Self::deserialize(valeur).map_err(|_| refusee())
    }

    /// Revalide chaque champ et résout le serveur.
    ///
    /// # Errors
    /// Un champ est refusé, ou le nom du serveur ne se résout pas.
    pub fn preparer(self) -> Result<Prete, String> {
        let saisie = Saisie {
            nom: String::new(),
            cle_privee: self.cle_privee,
            cle_partagee: self.cle_partagee.unwrap_or_default(),
            adresses: self.adresses.join(", "),
            cle_publique: self.cle_publique,
            serveur: self.serveur,
            entretien: self.entretien.to_string(),
        };
        let valide = saisie.valider(None, None).map_err(|_| refusee())?;
        let adresses = valide
            .adresses
            .iter()
            .map(|a| {
                let (ip, prefixe) = a.split_once('/').ok_or_else(refusee)?;
                let ip: IpAddr = ip.parse().map_err(|_| refusee())?;
                Ok((ip, prefixe.parse().map_err(|_| refusee())?))
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Prete {
            par_adresse: valide.serveur.parse::<SocketAddr>().is_ok(),
            configuration: Configuration {
                cle_privee: cle(&valide.cle_privee)?,
                port_ecoute: 0,
                serveur: Serveur {
                    cle_publique: cle(&valide.cle_publique)?,
                    cle_partagee: valide.cle_partagee.as_deref().map(cle).transpose()?,
                    adresse: resoudre(&valide.serveur)?,
                    entretien: valide.entretien,
                },
            },
            // Le DNS du tunnel est posé avec le résolveur.
            reglage: Reglage {
                adresses,
                dns: Vec::new(),
            },
        })
    }
}

/// Les réglages du blocage des pubs, tels que l'interface les tient.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Blocage {
    pub actif: bool,
    pub liste: Liste,
    pub exceptions: Vec<String>,
}

impl Blocage {
    /// Deux cents exceptions au plus, chacune un nom de domaine.
    fn valider(self) -> Result<Self, String> {
        let valides = self.exceptions.len() <= blocage::EXCEPTIONS_MAX
            && self.exceptions.iter().all(|e| blocage::domaine(e).is_some());
        valides
            .then_some(self)
            .ok_or_else(|| "réglage du blocage refusé".to_owned())
    }

    /// Lit et valide la demande.
    ///
    /// # Errors
    /// Un champ inconnu ou refusé.
    pub fn lire(valeur: &Value) -> Result<Self, String> {
        Self::deserialize(valeur)
            .map_err(|_| "réglage du blocage refusé".to_owned())?
            .valider()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Activation {
    profil: Demande,
    blocage: Blocage,
    verrou: bool,
}

/// La demande d'activation : le profil du tunnel, le blocage et le verrou au démarrage.
///
/// # Errors
/// La forme ou une valeur est refusée.
pub fn activation(valeur: &Value) -> Result<(Demande, Blocage, bool), String> {
    let lue = Activation::deserialize(valeur).map_err(|_| refusee())?;
    Ok((lue.profil, lue.blocage.valider()?, lue.verrou))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangementDeBlocage {
    blocage: Blocage,
    forcer: bool,
}

/// Un changement du blocage ; `forcer` retélécharge la liste.
///
/// # Errors
/// La forme ou une valeur est refusée.
pub fn reglage_blocage(valeur: &Value) -> Result<(Blocage, bool), String> {
    let lue = ChangementDeBlocage::deserialize(valeur).map_err(|_| "réglage du blocage refusé".to_owned())?;
    Ok((lue.blocage.valider()?, lue.forcer))
}

/// Une demande « oui ou non ».
///
/// # Errors
/// La demande n'est pas un booléen.
pub fn oui(valeur: &Value) -> Result<bool, String> {
    valeur.as_bool().ok_or_else(|| "demande refusée".to_owned())
}

/// La durée d'une pause du blocage, de 0 (reprendre) à 120 minutes.
///
/// # Errors
/// Hors de ces bornes.
pub fn minutes(valeur: &Value) -> Result<u64, String> {
    valeur
        .get("minutes")
        .and_then(Value::as_u64)
        .filter(|m| *m <= 120)
        .ok_or_else(|| "durée de pause refusée".to_owned())
}

/// Une demande aux clés d'exemple, qui ne protègent rien.
#[cfg(test)]
pub(super) fn exemple() -> Value {
    let cle = |octet: u8| BASE64_STANDARD.encode([octet; 32]);
    serde_json::json!({
        "clePrivee": cle(1),
        "clePartagee": cle(3),
        "clePublique": cle(2),
        "serveur": "203.0.113.10:51820",
        "adresses": ["10.2.0.2/32", "fd00::2/128"],
        "entretien": 25,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avec(champ: &str, valeur: Value) -> Result<Prete, String> {
        let mut demande = exemple();
        demande[champ] = valeur;
        Demande::lire(&demande)?.preparer()
    }

    #[test]
    fn une_demande_complete_devient_une_configuration() {
        let prete = Demande::lire(&exemple()).unwrap().preparer().unwrap();
        assert_eq!(prete.configuration.cle_privee, [1; 32]);
        assert_eq!(prete.configuration.serveur.cle_partagee, Some([3; 32]));
        assert_eq!(
            prete.configuration.serveur.adresse.to_string(),
            "203.0.113.10:51820"
        );
        assert_eq!(prete.configuration.serveur.entretien, 25);
        assert_eq!(prete.reglage.adresses.len(), 2);
    }

    #[test]
    fn chaque_champ_est_revalide_sans_rien_recopier() {
        for (champ, valeur) in [
            ("clePrivee", Value::from("secret-mal-collé")),
            ("clePrivee", Value::from("")),
            ("clePublique", Value::from("x")),
            ("clePartagee", Value::from("x")),
            ("serveur", Value::from("203.0.113.10")),
            ("serveur", Value::from("a b:1")),
            ("adresses", serde_json::json!(["pas une adresse"])),
            ("adresses", serde_json::json!([])),
        ] {
            let erreur = avec(champ, valeur).err().unwrap_or_default();
            assert!(erreur.starts_with("profil refusé"), "{champ} : {erreur}");
            assert!(!erreur.contains("secret"), "{erreur}");
        }
    }

    #[test]
    fn le_blocage_et_la_pause_sont_bornes() {
        let bon = serde_json::json!({ "actif": true, "liste": "grande", "exceptions": ["a.fr"] });
        assert!(Blocage::lire(&bon).is_ok());
        for faux in [
            serde_json::json!({ "actif": true, "liste": "autre", "exceptions": [] }),
            serde_json::json!({ "actif": true, "liste": "grande", "exceptions": ["a b"] }),
            serde_json::json!({ "actif": true, "liste": "grande", "exceptions": vec!["a.fr"; 201] }),
        ] {
            assert!(Blocage::lire(&faux).is_err());
        }
        assert_eq!(minutes(&serde_json::json!({ "minutes": 10 })), Ok(10));
        assert!(minutes(&serde_json::json!({ "minutes": 121 })).is_err());
        assert!(minutes(&Value::Null).is_err());
    }

    #[test]
    fn un_champ_en_trop_est_refuse() {
        assert!(avec("commande", Value::from("calc.exe")).is_err());
    }
}
