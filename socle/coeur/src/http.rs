//! Le client HTTPS des applis Aria (fonction `http`, que `fenetre` et `telechargement` activent) : HTTPS seulement,
//! TLS de Windows (SChannel), certificats et proxy de Windows. Toute requête d'une appli vers Internet part d'un
//! client construit ici, celles du socle comprises (mises à jour, téléchargement vérifié).
//!
//! Pourquoi un seul endroit : `ureq` est compilé avec `native-tls` seul, mais son fournisseur TLS par défaut est
//! `rustls`. Un client construit sans `TlsProvider::NativeTls` panique à sa première requête HTTPS, et l'appli
//! s'arrête (Aria Vault 0.9.0 se fermait ainsi à la demande d'un certificat). La règle clippy de la stack
//! (`disallowed-methods`) refuse donc de construire un client `ureq` dans l'appli.
//!
//! ```ignore
//! use std::time::Duration;
//! use aria_coeur::http;
//!
//! let reponse = http::client(Duration::from_secs(30)).get("https://api.exemple.fr/etat").call();
//! ```

use std::time::Duration;

use ureq::Agent;
use ureq::config::ConfigBuilder;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::typestate::AgentScope;

use crate::identite;

/// `ureq` lui-même, à la version du socle : ses types (`Agent`, `Error`, `http`…) pour l'appli, qui n'ajoute pas sa
/// propre dépendance à `ureq`.
pub use ureq;

/// La configuration de départ d'un client : HTTPS seulement, TLS et certificats de Windows, proxy de Windows,
/// `User-Agent` « Aria-Nom/version ». L'appli y ajoute ce qui lui est propre (délais, en-têtes) puis
/// `.build().into()` ; elle ne retire jamais le choix du TLS.
// Le seul endroit qui construit un client `ureq` : la règle `disallowed-methods` de clippy.toml le refuse partout
// ailleurs, justement pour que le choix du TLS de Windows ne soit jamais oublié.
#[allow(clippy::disallowed_methods)]
pub fn configuration() -> ConfigBuilder<AgentScope> {
    Agent::config_builder()
        .https_only(true)
        .user_agent(format!("{}/{}", identite::nom_exe(), identite::version()))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
}

/// Un client prêt à servir, dont chaque requête est bornée à `delai`, de la connexion à la fin de la réponse.
pub fn client(delai: Duration) -> Agent {
    configuration().timeout_global(Some(delai)).build().into()
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, TcpListener};
    use std::thread;

    use super::*;

    #[test]
    fn une_requete_https_rend_une_erreur_et_ne_panique_pas() {
        // Un serveur qui accepte puis ferme, sans TLS. Sans le choix de `NativeTls`, `ureq` paniquerait ici
        // (« provider is Rustls but feature is not enabled ») au lieu de rendre une erreur.
        let ecouteur = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = ecouteur.local_addr().unwrap().port();
        let serveur = thread::spawn(move || drop(ecouteur.accept()));
        let resultat = client(Duration::from_secs(10))
            .get(format!("https://127.0.0.1:{port}/"))
            .call();
        assert!(resultat.is_err());
        serveur.join().unwrap();
    }

    #[test]
    fn une_adresse_http_est_refusee() {
        let erreur = client(Duration::from_secs(5))
            .get("http://127.0.0.1:9/")
            .call()
            .unwrap_err();
        assert!(matches!(erreur, ureq::Error::RequireHttpsOnly(_)), "{erreur}");
    }
}
