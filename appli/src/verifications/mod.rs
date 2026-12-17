//! Ce que la page « Tests » vérifie sans droits : l'adresse IP que les sites voient, et le DNS sécurisé des
//! navigateurs.

pub mod navigateurs;

use std::net::IpAddr;
use std::time::Duration;

use aria_coeur::http;
use serde::Serialize;

/// Deux noms distincts : le premier ne répond qu'en IPv4, le second qu'en IPv6.
const ECHO_V4: &str = "https://api.ipify.org";
const ECHO_V6: &str = "https://api6.ipify.org";
const DELAI: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Adresses {
    pub v4: Option<String>,
    pub v6: Option<String>,
}

/// L'adresse annoncée par un service d'écho, si c'en est bien une.
fn lire(texte: &str, v6: bool) -> Option<String> {
    let adresse: IpAddr = texte.trim().parse().ok()?;
    (adresse.is_ipv6() == v6).then(|| adresse.to_string())
}

/// Sans le proxy de Windows : c'est la vraie sortie du PC qu'on mesure.
fn demander(url: &str, v6: bool) -> Option<String> {
    let client: http::ureq::Agent = http::configuration()
        .proxy(None)
        .timeout_global(Some(DELAI))
        .build()
        .into();
    let texte = client
        .get(url)
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(64)
        .read_to_string()
        .ok()?;
    lire(&texte, v6)
}

/// Les adresses publiques du moment ; une famille absente ne répond pas.
#[must_use]
pub fn mesurer() -> Adresses {
    let v6 = std::thread::spawn(|| demander(ECHO_V6, true));
    Adresses {
        v4: demander(ECHO_V4, false),
        v6: v6.join().ok().flatten(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seule_une_adresse_de_la_bonne_famille_est_retenue() {
        assert_eq!(lire(" 203.0.113.10\n", false), Some("203.0.113.10".to_owned()));
        assert_eq!(lire("2001:db8::1", true), Some("2001:db8::1".to_owned()));
        assert_eq!(lire("203.0.113.10", true), None);
        assert_eq!(lire("<html>portail</html>", false), None);
    }
}
