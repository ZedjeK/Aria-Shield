//! La saisie d'un profil, telle qu'elle vient du formulaire ou d'un fichier `.conf`, et sa validation champ par champ.
//! Rien de ce qui est saisi ne revient dans un message d'erreur : une clé collée au mauvais endroit ne s'affiche pas.

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::Deserialize;

/// La longueur au plus d'un nom de profil, en caractères.
pub const NOM_MAX: usize = 40;
/// Le nombre au plus d'adresses d'un profil dans le tunnel.
const ADRESSES_MAX: usize = 8;
/// L'entretien par défaut, en secondes.
const ENTRETIEN_PAR_DEFAUT: u16 = 25;
const CLE_ATTENDUE: &str = "clé invalide : 44 caractères en base64, terminés par « = »";

/// Ce que l'interface envoie. Une clé laissée vide garde celle déjà enregistrée. Ni `Debug` ni affichage : deux
/// champs sont secrets.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Saisie {
    pub nom: String,
    pub cle_privee: String,
    pub cle_partagee: String,
    pub adresses: String,
    pub cle_publique: String,
    pub serveur: String,
    pub entretien: String,
}

/// Un message par champ refusé, sous le nom que l'interface donne au champ.
pub type Erreurs = BTreeMap<&'static str, String>;

/// Une saisie acceptée, clés comprises.
pub struct Valide {
    pub nom: String,
    pub serveur: String,
    pub cle_publique: String,
    pub adresses: Vec<String>,
    pub entretien: u16,
    pub cle_privee: String,
    pub cle_partagee: Option<String>,
}

/// Une clé WireGuard : 32 octets en base64.
fn cle_valide(cle: &str) -> bool {
    cle.len() == 44 && BASE64_STANDARD.decode(cle).is_ok_and(|o| o.len() == 32)
}

/// Le nom d'un serveur : des étiquettes de lettres, chiffres, tirets et soulignés, et au moins une lettre (sinon
/// c'est une adresse mal écrite).
fn nom_d_hote(hote: &str) -> bool {
    let etiquette = |e: &str| {
        (1..=63).contains(&e.len())
            && !e.starts_with('-')
            && !e.ends_with('-')
            && e.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    };
    hote.len() <= 253
        && hote.bytes().any(|c| c.is_ascii_alphabetic())
        && hote.strip_suffix('.').unwrap_or(hote).split('.').all(etiquette)
}

/// Le point d'accès : « IPv4:port », « [IPv6]:port » ou « nom:port ».
fn serveur(texte: &str) -> Option<String> {
    if texte.contains('%') {
        return None;
    }
    if let Ok(adresse) = texte.parse::<SocketAddr>() {
        return (adresse.port() != 0).then(|| adresse.to_string());
    }
    let (hote, port) = texte.rsplit_once(':')?;
    let port: u16 = port.parse().ok().filter(|p| *p != 0)?;
    nom_d_hote(hote).then(|| format!("{hote}:{port}"))
}

/// Une adresse dans le tunnel, avec ou sans longueur de préfixe.
fn adresse(texte: &str) -> Option<String> {
    let (ip, prefixe) = match texte.split_once('/') {
        Some((ip, prefixe)) => (ip, Some(prefixe)),
        None => (texte, None),
    };
    let ip: IpAddr = ip.parse().ok()?;
    let entier = if ip.is_ipv4() { 32 } else { 128 };
    let prefixe: u8 = match prefixe {
        Some(p) => p.parse().ok().filter(|p| *p <= entier)?,
        None => entier,
    };
    Some(format!("{ip}/{prefixe}"))
}

/// Découpe une liste saisie librement : virgules, points-virgules, espaces ou retours à la ligne.
pub(super) fn liste(texte: &str) -> impl Iterator<Item = &str> {
    texte
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|e| !e.is_empty())
}

impl Saisie {
    /// Valide la saisie. `ancienne_privee` et `ancienne_partagee` servent quand le champ est vide.
    ///
    /// # Errors
    /// Un message par champ refusé.
    pub fn valider(
        &self,
        ancienne_privee: Option<&str>,
        ancienne_partagee: Option<&str>,
    ) -> Result<Valide, Erreurs> {
        let mut erreurs = Erreurs::new();
        let mut refuser = |champ: &'static str, message: &str| {
            erreurs.insert(champ, message.to_owned());
        };

        let nom = match self.nom.trim() {
            "" => "Mon VPN",
            nom => nom,
        };
        if nom.chars().count() > NOM_MAX {
            refuser("nom", "40 caractères au plus");
        } else if nom.chars().any(char::is_control) {
            refuser("nom", "caractères non permis");
        }

        let cle_privee = match self.cle_privee.trim() {
            "" => ancienne_privee.unwrap_or_default(),
            cle => cle,
        };
        if cle_privee.is_empty() {
            refuser("clePrivee", "obligatoire");
        } else if !cle_valide(cle_privee) {
            refuser("clePrivee", CLE_ATTENDUE);
        }

        let cle_partagee = match self.cle_partagee.trim() {
            "" => ancienne_partagee,
            cle => Some(cle),
        };
        if cle_partagee.is_some_and(|c| !cle_valide(c)) {
            refuser("clePartagee", CLE_ATTENDUE);
        }

        let cle_publique = self.cle_publique.trim();
        if cle_publique.is_empty() {
            refuser("clePublique", "obligatoire");
        } else if !cle_valide(cle_publique) {
            refuser("clePublique", CLE_ATTENDUE);
        } else if cle_publique == cle_privee {
            refuser(
                "clePublique",
                "il faut la clé publique du serveur, pas ta clé privée",
            );
        }

        let mut adresses = Vec::new();
        for texte in liste(&self.adresses).take(ADRESSES_MAX + 1) {
            match adresse(texte) {
                Some(a) => adresses.push(a),
                None => refuser("adresses", "adresse non valide (exemple : 10.2.0.2/32)"),
            }
        }
        if liste(&self.adresses).next().is_none() {
            refuser("adresses", "obligatoire");
        } else if adresses.len() > ADRESSES_MAX {
            refuser("adresses", "8 adresses au plus");
        }

        let point = self.serveur.trim();
        let point_d_acces = serveur(point);
        if point.is_empty() {
            refuser("serveur", "obligatoire");
        } else if point_d_acces.is_none() {
            refuser(
                "serveur",
                "format attendu : adresse:port (exemple : 203.0.113.10:51820)",
            );
        }

        let entretien = match self.entretien.trim() {
            "" => Some(ENTRETIEN_PAR_DEFAUT),
            texte => texte.parse::<u16>().ok(),
        };
        if entretien.is_none() {
            refuser("entretien", "un nombre de secondes entre 0 et 65535");
        }

        match (point_d_acces, entretien) {
            (Some(serveur), Some(entretien)) if erreurs.is_empty() => Ok(Valide {
                nom: nom.to_owned(),
                serveur,
                cle_publique: cle_publique.to_owned(),
                adresses,
                entretien,
                cle_privee: cle_privee.to_owned(),
                cle_partagee: cle_partagee.map(str::to_owned),
            }),
            _ => Err(erreurs),
        }
    }
}

#[cfg(test)]
pub(crate) mod essais {
    use super::*;

    /// Une clé de la bonne forme, fabriquée pour l'essai : elle ne protège rien.
    pub(crate) fn cle(octet: u8) -> String {
        BASE64_STANDARD.encode([octet; 32])
    }

    pub(crate) fn saisie() -> Saisie {
        Saisie {
            nom: "Exemple Pays-Bas".to_owned(),
            cle_privee: cle(1),
            cle_partagee: String::new(),
            adresses: "10.2.0.2/32, fd00::2".to_owned(),
            cle_publique: cle(2),
            serveur: "203.0.113.10:51820".to_owned(),
            entretien: String::new(),
        }
    }

    #[test]
    fn une_saisie_complete_est_mise_en_forme() {
        let v = saisie().valider(None, None).ok().unwrap();
        assert_eq!(v.adresses, ["10.2.0.2/32", "fd00::2/128"]);
        assert_eq!(v.entretien, 25);
        assert_eq!(v.cle_partagee, None);
    }

    #[test]
    fn chaque_champ_faux_est_dit_sans_recopier_la_saisie() {
        let faux = Saisie {
            nom: "x".repeat(41),
            cle_privee: "abc".to_owned(),
            cle_partagee: "def".to_owned(),
            adresses: "10.2.0.300".to_owned(),
            cle_publique: "ghi".to_owned(),
            serveur: "sans-port".to_owned(),
            entretien: "70000".to_owned(),
        };
        let erreurs = faux.valider(None, None).err().unwrap();
        assert_eq!(erreurs.len(), 7);
        for message in erreurs.values() {
            for saisi in ["abc", "def", "ghi", "300", "sans-port", "70000"] {
                assert!(!message.contains(saisi), "{message}");
            }
        }
    }

    #[test]
    fn les_cles_deja_enregistrees_servent_quand_le_champ_est_vide() {
        let vide = Saisie {
            cle_privee: String::new(),
            ..saisie()
        };
        assert!(vide.valider(None, None).is_err());
        let v = vide.valider(Some(&cle(7)), Some(&cle(8))).ok().unwrap();
        assert_eq!((v.cle_privee, v.cle_partagee), (cle(7), Some(cle(8))));
    }

    #[test]
    fn la_cle_privee_collee_a_la_place_de_la_publique_est_refusee() {
        let faux = Saisie {
            cle_publique: cle(1),
            ..saisie()
        };
        assert!(
            faux.valider(None, None)
                .err()
                .unwrap()
                .contains_key("clePublique")
        );
    }

    #[test]
    fn les_points_d_acces_acceptes_et_refuses() {
        for (saisi, attendu) in [
            ("203.0.113.10:51820", "203.0.113.10:51820"),
            ("[2001:db8::1]:51820", "[2001:db8::1]:51820"),
            ("nl.exemple.net:51820", "nl.exemple.net:51820"),
        ] {
            assert_eq!(serveur(saisi).as_deref(), Some(attendu), "{saisi}");
        }
        for faux in [
            "203.0.113.10",
            "203.0.113.10:0",
            "300.1.1.1:51820",
            "2001:db8::1:51820",
            "[fe80::1%3]:51820",
            "nl exemple:51820",
            "-a.exemple:51820",
            "a..b:51820",
            ":51820",
            "nl.exemple.net:99999",
        ] {
            assert_eq!(serveur(faux), None, "{faux}");
        }
    }

    #[test]
    fn les_adresses_sont_bornees() {
        assert_eq!(adresse("10.0.0.1/33"), None);
        assert_eq!(adresse("fd00::1/129"), None);
        let trop = Saisie {
            adresses: (1..=9)
                .map(|n| format!("10.0.0.{n}"))
                .collect::<Vec<_>>()
                .join(" "),
            ..saisie()
        };
        assert!(trop.valider(None, None).is_err());
    }
}
