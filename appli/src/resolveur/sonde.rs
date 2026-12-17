//! Une question DNS à un serveur, pour vérifier que le résolveur répond et qu'il valide DNSSEC. Juste ce qu'il faut du
//! protocole : une question de type A, et le code de la réponse avec son nombre d'enregistrements.

use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

pub const SANS_ERREUR: u8 = 0;
pub const ECHEC_SERVEUR: u8 = 2;

/// Ce qu'une réponse dit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reponse {
    pub code: u8,
    pub enregistrements: u16,
}

/// La question « quelle est l'adresse IPv4 de `nom` ? », avec la récursion demandée.
fn question(id: u16, nom: &str) -> Result<Vec<u8>, String> {
    let nom = nom.strip_suffix('.').unwrap_or(nom);
    let mut message = Vec::with_capacity(32 + nom.len());
    message.extend_from_slice(&id.to_be_bytes());
    message.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]);
    for etiquette in nom.split('.') {
        let longueur = u8::try_from(etiquette.len())
            .ok()
            .filter(|l| (1..=63).contains(l))
            .ok_or_else(|| "nom de domaine invalide".to_owned())?;
        message.push(longueur);
        message.extend_from_slice(etiquette.as_bytes());
    }
    message.extend_from_slice(&[0, 0, 1, 0, 1]);
    Ok(message)
}

fn lire(id: u16, message: &[u8]) -> Result<Reponse, String> {
    let [a, b, drapeaux, codes, _, _, c, d, ..] = *message else {
        return Err("réponse DNS trop courte".to_owned());
    };
    if message.len() < 12 {
        return Err("réponse DNS trop courte".to_owned());
    }
    if u16::from_be_bytes([a, b]) != id || drapeaux & 0x80 == 0 {
        return Err("réponse DNS inattendue".to_owned());
    }
    Ok(Reponse {
        code: codes & 0x0F,
        enregistrements: u16::from_be_bytes([c, d]),
    })
}

/// Interroge `serveur` sur `nom`.
///
/// # Errors
/// Le serveur ne répond pas dans le délai, ou sa réponse n'en est pas une.
pub fn interroger(serveur: SocketAddr, nom: &str, delai: Duration) -> Result<Reponse, String> {
    let mut id = [0_u8; 2];
    getrandom::fill(&mut id).map_err(|e| format!("Windows n'a pas tiré d'identifiant : {e}"))?;
    let id = u16::from_be_bytes(id);
    let message = question(id, nom)?;
    let echec = |e: std::io::Error| format!("pas de réponse du résolveur : {e}");
    let local = if serveur.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
    let prise = UdpSocket::bind(local).map_err(echec)?;
    prise.set_read_timeout(Some(delai)).map_err(echec)?;
    prise.connect(serveur).map_err(echec)?;
    prise.send(&message).map_err(echec)?;
    let mut recu = [0_u8; 4096];
    let lus = prise.recv(&mut recu).map_err(echec)?;
    lire(id, recu.get(..lus).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_question_suit_le_protocole() {
        let attendu = [
            0xBE, 0xEF, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0, 7, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 3,
            b'c', b'o', b'm', 0, 0, 1, 0, 1,
        ];
        assert_eq!(question(0xBEEF, "example.com.").unwrap(), attendu);
        assert!(question(1, "mauvais..nom").is_err());
    }

    #[test]
    fn la_reponse_donne_son_code_et_son_nombre() {
        let message = [0x12, 0x34, 0x81, 0x82, 0, 1, 0, 0, 0, 0, 0, 0];
        assert_eq!(
            lire(0x1234, &message).unwrap(),
            Reponse {
                code: ECHEC_SERVEUR,
                enregistrements: 0
            }
        );
        let message = [0x12, 0x34, 0x81, 0x80, 0, 1, 0, 2, 0, 0, 0, 0];
        assert_eq!(lire(0x1234, &message).unwrap().enregistrements, 2);
        assert!(lire(0x9999, &message).is_err());
        assert!(lire(0x1234, &message[..5]).is_err());
    }

    #[test]
    fn un_serveur_muet_rend_une_erreur() {
        let muet = UdpSocket::bind("127.0.0.1:0").unwrap();
        let adresse = muet.local_addr().unwrap();
        assert!(interroger(adresse, "example.com", Duration::from_millis(100)).is_err());
    }
}
