//! La lecture d'un fichier `.conf` WireGuard (format wg-quick). Seules les valeurs utiles sont gardées. Les commandes
//! (`PostUp`…) ne sont jamais exécutées : elles sont ignorées et signalées. Le contenu du fichier ne revient pas dans
//! les messages : une ligne mal écrite peut être une clé.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::Read;
use std::net::IpAddr;
use std::path::Path;

use super::saisie::{NOM_MAX, Saisie, liste};

/// La taille au plus d'un fichier : un vrai fait moins d'un kilo-octet.
const TAILLE_MAX: u64 = 64 * 1024;

/// Le nom de profil tiré du nom de fichier (« wg_NL-12.conf » donne « wg NL-12 »).
pub fn nom_du_fichier(chemin: &Path) -> String {
    let nom = chemin
        .file_stem()
        .map(|n| n.to_string_lossy().replace('_', " "))
        .unwrap_or_default();
    nom.trim()
        .chars()
        .take(NOM_MAX)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Le texte d'un fichier ordinaire d'au plus [`TAILLE_MAX`] octets.
///
/// # Errors
/// Le fichier ne se lit pas, n'est pas un fichier, est trop gros ou n'est pas un texte.
pub fn lire_fichier(chemin: &Path) -> Result<String, &'static str> {
    let ouvert = File::open(chemin).map_err(|_| "fichier illisible")?;
    if !ouvert.metadata().is_ok_and(|m| m.is_file()) {
        return Err("ce n'est pas un fichier");
    }
    let mut octets = Vec::new();
    ouvert
        .take(TAILLE_MAX + 1)
        .read_to_end(&mut octets)
        .map_err(|_| "fichier illisible")?;
    if octets.len() as u64 > TAILLE_MAX {
        return Err("fichier trop gros pour une configuration WireGuard");
    }
    String::from_utf8(octets).map_err(|_| "fichier illisible : ce n'est pas un texte")
}

/// La liste `AllowedIPs` couvre-t-elle tout l'IPv4 ?
fn couvre_tout(valeur: &str) -> bool {
    liste(valeur).any(|entree| {
        entree
            .split_once('/')
            .is_some_and(|(ip, prefixe)| prefixe == "0" && matches!(ip.parse::<IpAddr>(), Ok(IpAddr::V4(_))))
    })
}

/// Ce que donne un fichier : la saisie à valider, et ce qui a été ignoré ou imposé.
///
/// # Errors
/// Le texte n'est pas une configuration WireGuard à un seul serveur.
pub fn lire(texte: &str, nom: &str) -> Result<(Saisie, Vec<String>), String> {
    let mut saisie = Saisie {
        nom: nom.to_owned(),
        ..Saisie::default()
    };
    let mut section = "";
    let mut serveurs = 0;
    let mut tout = None;
    let mut adresses: Vec<&str> = Vec::new();
    let mut ignores = BTreeSet::new();

    for (rang, brute) in texte.trim_start_matches('\u{feff}').lines().enumerate() {
        let ligne = brute.split(['#', ';']).next().unwrap_or_default().trim();
        if ligne.is_empty() {
            continue;
        }
        let ici = rang + 1;
        if let Some(titre) = ligne.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = match titre.trim().to_lowercase().as_str() {
                "interface" => "interface",
                "peer" => {
                    serveurs += 1;
                    "peer"
                }
                _ => return Err(format!("ligne {ici} : section inconnue")),
            };
            continue;
        }
        let Some((cle, valeur)) = ligne.split_once('=') else {
            return Err(format!("ligne {ici} : « clé = valeur » attendu"));
        };
        let (cle, valeur) = (cle.trim().to_lowercase(), valeur.trim());
        match (section, cle.as_str()) {
            ("", _) => return Err(format!("ligne {ici} : valeur hors de toute section")),
            ("interface", "privatekey") => valeur.clone_into(&mut saisie.cle_privee),
            ("interface", "address") => adresses.push(valeur),
            ("interface", "dns") => {
                ignores.insert("DNS ignoré : le résolveur d'Aria répond à travers le tunnel");
            }
            ("interface", "preup" | "postup" | "predown" | "postdown") => {
                ignores.insert("commandes PreUp, PostUp… ignorées : Aria n'exécute rien venant d'un fichier");
            }
            ("peer", "publickey") => valeur.clone_into(&mut saisie.cle_publique),
            ("peer", "presharedkey") => valeur.clone_into(&mut saisie.cle_partagee),
            ("peer", "endpoint") => valeur.clone_into(&mut saisie.serveur),
            ("peer", "persistentkeepalive") => valeur.clone_into(&mut saisie.entretien),
            ("peer", "allowedips") => tout = Some(tout.unwrap_or(false) || couvre_tout(valeur)),
            (_, "listenport") => {
                ignores.insert("ListenPort ignoré (inutile ici)");
            }
            (_, "mtu") => {
                ignores.insert("MTU ignoré : Aria impose 1420");
            }
            (_, "table" | "fwmark" | "saveconfig") => {
                ignores.insert("Table, FwMark et SaveConfig ignorés (réglages de Linux)");
            }
            _ => {
                ignores.insert("lignes inconnues ignorées");
            }
        }
    }

    match serveurs {
        0 => return Err("aucune section [Peer] : la configuration WireGuard est incomplète".to_owned()),
        1 => {}
        _ => return Err("plusieurs serveurs [Peer] : Aria n'en gère qu'un par profil".to_owned()),
    }
    saisie.adresses = adresses.join(", ");
    let mut notes: Vec<String> = Vec::new();
    if tout == Some(false) {
        notes.push("AllowedIPs ignoré : Aria fait passer tout le trafic dans le tunnel".to_owned());
    }
    notes.extend(ignores.into_iter().map(str::to_owned));
    Ok((saisie, notes))
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::profils::saisie::essais::cle;

    fn fichier() -> String {
        format!(
            "\u{feff}# fournisseur\r\n[Interface]\r\nPrivateKey = {}\r\nAddress = 10.2.0.2/32\r\n\
             Address = fd00::2/128\r\nDNS = 10.2.0.1\r\nPostUp = calc.exe\r\nMTU = 1280\r\n\r\n[Peer]\r\n\
             PublicKey = {}\r\nPresharedKey = {} ; en plus\r\nAllowedIPs = 0.0.0.0/0, ::/0\r\n\
             Endpoint = 203.0.113.10:51820\r\nPersistentKeepalive = 15\r\n",
            cle(1),
            cle(2),
            cle(3)
        )
    }

    #[test]
    fn un_fichier_wg_quick_donne_une_saisie_valide() {
        let (saisie, notes) = lire(&fichier(), "wg NL").unwrap();
        let v = saisie.valider(None, None).ok().unwrap();
        assert_eq!(v.nom, "wg NL");
        assert_eq!(v.cle_privee, cle(1));
        assert_eq!(v.cle_partagee, Some(cle(3)));
        assert_eq!(v.adresses, ["10.2.0.2/32", "fd00::2/128"]);
        assert_eq!(v.entretien, 15);
        assert_eq!(notes.len(), 3);
        assert!(!notes.join(" ").contains("calc"), "{notes:?}");
    }

    #[test]
    fn un_tunnel_partiel_est_dit_et_non_suivi() {
        let partiel = fichier().replace("0.0.0.0/0, ::/0", "10.0.0.0/8");
        let (_, notes) = lire(&partiel, "a").unwrap();
        assert!(notes.first().unwrap().starts_with("AllowedIPs ignoré"));
    }

    #[test]
    fn les_fichiers_incomplets_ou_doubles_sont_refuses() {
        assert!(lire("[Interface]\nPrivateKey = x\n", "a").is_err());
        assert!(lire(&format!("{}[Peer]\n", fichier()), "a").is_err());
        assert!(lire("PrivateKey = x\n", "a").is_err());
        assert!(lire("[Autre]\n", "a").is_err());
    }

    #[test]
    fn une_ligne_perdue_ne_s_affiche_pas() {
        let perdue = fichier().replace("MTU = 1280", &cle(9));
        let (_, notes) = lire(&perdue, "a").unwrap();
        assert!(
            !notes
                .join(" ")
                .to_lowercase()
                .contains(&cle(9).to_lowercase()[..20])
        );
        let erreur = lire(&format!("[Interface]\n[{}]\n", cle(9)), "a").err().unwrap();
        assert!(!erreur.contains(&cle(9)), "{erreur}");
    }

    #[test]
    fn un_fichier_abime_se_refuse_ou_se_lit_sans_paniquer() {
        crate::alea::abimer(fichier().as_bytes(), 5_000, |abime| {
            if let Ok((saisie, _)) = lire(&String::from_utf8_lossy(abime), "a") {
                let _ = saisie.valider(None, None);
            }
        });
    }

    #[test]
    fn le_nom_vient_du_fichier() {
        assert_eq!(nom_du_fichier(Path::new(r"C:\x\wg_NL-12.conf")), "wg NL-12");
        let long = format!("{}.conf", "a".repeat(60));
        assert_eq!(nom_du_fichier(Path::new(&long)).chars().count(), NOM_MAX);
    }

    #[test]
    fn un_fichier_trop_gros_est_refuse() {
        let temp = tempfile::tempdir().unwrap();
        let chemin = temp.path().join("gros.conf");
        std::fs::write(&chemin, "#".repeat(65 * 1024)).unwrap();
        assert!(lire_fichier(&chemin).is_err());
        assert!(lire_fichier(temp.path()).is_err());
    }
}
