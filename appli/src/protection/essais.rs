//! La protection de bout en bout, entre des cartes locales : dans Windows Sandbox seulement.

use std::path::PathBuf;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde_json::{Value, json};

use super::*;
use crate::tunnel::wgnt::{Configuration, Serveur};

/// Les clés d'exemple publiques de la RFC 7748, section 6.1 : aucune ne protège rien.
const PRIVEE_A: &str = "77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a";
const PUBLIQUE_A: &str = "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a";
const PRIVEE_B: &str = "5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb";
const PUBLIQUE_B: &str = "de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f";

fn octets(hexa: &str) -> [u8; 32] {
    std::array::from_fn(|i| u8::from_str_radix(&hexa[2 * i..2 * i + 2], 16).unwrap())
}

fn demande_vers(port: u16, adresse: &str) -> Value {
    json!({
        "clePrivee": BASE64_STANDARD.encode(octets(PRIVEE_A)),
        "clePartagee": Value::Null,
        "clePublique": BASE64_STANDARD.encode(octets(PUBLIQUE_B)),
        "serveur": format!("127.0.0.1:{port}"),
        "adresses": [adresse],
        "entretien": 1,
    })
}

/// Un « serveur » : une carte locale qui écoute sur `port` et connaît la clé publique du client.
fn serveur(pilote: &'static Pilote, nom: &str, guid: u128, port: u16) -> Carte<'static> {
    let carte = pilote.creer_carte(nom, &GUID::from_u128(guid)).unwrap();
    carte
        .configurer(&Configuration {
            cle_privee: octets(PRIVEE_B),
            port_ecoute: port,
            serveur: Serveur {
                cle_publique: octets(PUBLIQUE_A),
                cle_partagee: None,
                adresse: "127.0.0.1:9".parse().unwrap(),
                entretien: 0,
            },
        })
        .unwrap();
    carte.monter(true).unwrap();
    carte
}

fn cartes_presentes() -> String {
    let sortie = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-Command",
            "@(Get-NetAdapter -Name Aria, Aria-Essai -ErrorAction SilentlyContinue).Count",
        ])
        .output()
        .unwrap();
    String::from_utf8_lossy(&sortie.stdout).trim().to_owned()
}

#[test]
#[ignore = "touche au réseau : à jouer dans Windows Sandbox"]
fn la_protection_s_ouvre_bascule_revient_et_se_retire() {
    assert_eq!(
        std::env::var("USERNAME").as_deref(),
        Ok("WDAGUtilityAccount"),
        "cet essai ne tourne que dans Windows Sandbox"
    );
    let dll = PathBuf::from(std::env::var_os("ARIA_PILOTE").unwrap());
    let pilote = PILOTE.get_or_init(|| Pilote::charger(&dll).unwrap());
    let client = Client { sid: String::new() };
    let premier = serveur(
        pilote,
        "Essai-B",
        0x6f1c_2f4a_0000_4000_8000_0000_0000_000b,
        51821,
    );
    let second = serveur(
        pilote,
        "Essai-C",
        0x6f1c_2f4a_0000_4000_8000_0000_0000_000c,
        51822,
    );
    let etat = || lire_etat_eleve(&client, &Value::Null).unwrap();

    println!("test d'un serveur muet");
    let refus = tester_eleve(&client, &demande_vers(51999, "10.99.0.2/32")).unwrap_err();
    assert!(refus.contains("n'a pas répondu"), "{refus}");
    println!("test d'un serveur qui répond");
    tester_eleve(&client, &demande_vers(51821, "10.99.0.2/32")).unwrap();

    let prete = |port: u16| {
        Demande::lire(&demande_vers(port, "10.99.0.2/32"))
            .unwrap()
            .preparer()
            .unwrap()
    };
    println!("activation sur un serveur muet : tout retombe");
    assert!(ouvrir(prete(51999), false).is_err());
    assert_eq!(etat()["actif"], false);

    println!("activation");
    let ouvert = ouvrir(prete(51821), false).unwrap();
    pose().tunnel = Some(ouvert);
    assert_eq!(etat()["actif"], true);
    assert!(etat()["poigneeDeMain"].is_u64(), "{}", etat());
    assert!(tester_eleve(&client, &demande_vers(51821, "10.99.0.2/32")).is_err());

    println!("bascule vers le second serveur, avec une autre adresse");
    basculer_eleve(&client, &demande_vers(51822, "10.99.0.3/32")).unwrap();
    assert!(etat()["poigneeDeMain"].is_u64(), "{}", etat());

    println!("bascule vers un serveur muet : retour au second");
    let refus = basculer_eleve(&client, &demande_vers(51999, "10.99.0.4/32")).unwrap_err();
    assert!(refus.contains("le profil d'avant est rétabli"), "{refus}");
    assert!(etat()["poigneeDeMain"].is_u64(), "{}", etat());

    println!("coupure");
    arreter_eleve(&client, &Value::Null).unwrap();
    assert_eq!(etat()["actif"], false);
    drop((premier, second));
    assert_eq!(cartes_presentes(), "0");
}

/// Tient deux serveurs locaux jusqu'à ce qu'on tue le processus : le script du bac s'y connecte avec l'exe livrable.
#[test]
#[ignore = "crée des cartes réseau : à jouer dans Windows Sandbox"]
fn tient_deux_serveurs_locaux() {
    assert_eq!(std::env::var("USERNAME").as_deref(), Ok("WDAGUtilityAccount"));
    let dll = PathBuf::from(std::env::var_os("ARIA_PILOTE").unwrap());
    let pilote = PILOTE.get_or_init(|| Pilote::charger(&dll).unwrap());
    let _premier = serveur(
        pilote,
        "Essai-B",
        0x6f1c_2f4a_0000_4000_8000_0000_0000_000b,
        51821,
    );
    let _second = serveur(
        pilote,
        "Essai-C",
        0x6f1c_2f4a_0000_4000_8000_0000_0000_000c,
        51822,
    );
    std::fs::write(std::env::var_os("ARIA_PRET").unwrap(), b"pret").unwrap();
    loop {
        std::thread::sleep(Duration::from_secs(60));
    }
}
