//! Le tunnel WireGuard : la carte « Aria » du pilote officiel, et ses réglages réseau. Il tourne dans le processus
//! élevé ; l'opération qui l'ouvre arrive avec l'issue « protéger ».

pub mod reseau;
pub mod wgnt;

use windows::core::GUID;

/// Le nom de la carte, tel que Windows l'affiche.
pub const NOM_CARTE: &str = "Aria";
/// Son identifiant fixe, celui de la 0.12 : Windows la reconnaît d'une session à l'autre.
pub const GUID_CARTE: GUID = GUID::from_values(
    0x4152_4941,
    0x5348,
    0x4c44,
    [0x8a, 0x1e, 0x57, 0x0c, 0x3d, 0x62, 0x91, 0x04],
);

#[cfg(test)]
mod essais {
    use std::net::IpAddr;
    use std::path::PathBuf;
    use std::process::Command;
    use std::time::{Duration, Instant};

    use super::*;

    /// Les clés d'exemple publiques de la RFC 7748, section 6.1 : aucune ne protège rien.
    fn cle(hexa: &str) -> [u8; 32] {
        std::array::from_fn(|i| u8::from_str_radix(&hexa[2 * i..2 * i + 2], 16).unwrap())
    }

    fn powershell(commande: &str) -> String {
        let sortie = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", commande])
            .output()
            .unwrap();
        String::from_utf8_lossy(&sortie.stdout).trim().to_owned()
    }

    fn configuration(privee: &str, publique: &str, ecoute: u16, serveur: u16) -> wgnt::Configuration {
        wgnt::Configuration {
            cle_privee: cle(privee),
            port_ecoute: ecoute,
            serveur: wgnt::Serveur {
                cle_publique: cle(publique),
                cle_partagee: None,
                adresse: format!("127.0.0.1:{serveur}").parse().unwrap(),
                entretien: 1,
            },
        }
    }

    /// Crée de vraies cartes et une route par défaut : dans Windows Sandbox seulement.
    #[test]
    #[ignore = "touche au réseau : à jouer dans Windows Sandbox"]
    fn le_tunnel_s_ouvre_et_se_retire() {
        assert_eq!(
            std::env::var("USERNAME").as_deref(),
            Ok("WDAGUtilityAccount"),
            "cet essai ne tourne que dans Windows Sandbox"
        );
        let dll = PathBuf::from(std::env::var_os("ARIA_PILOTE").unwrap());
        const PRIVEE_A: &str = "77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a";
        const PUBLIQUE_A: &str = "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a";
        const PRIVEE_B: &str = "5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb";
        const PUBLIQUE_B: &str = "de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f";

        let pilote = wgnt::Pilote::charger(&dll).unwrap();
        {
            let aria = pilote.creer_carte(NOM_CARTE, &GUID_CARTE).unwrap();
            let guid_b = GUID::from_u128(0x6f1c_2f4a_0000_4000_8000_0000_0000_000b);
            let pair = pilote.creer_carte("Essai-B", &guid_b).unwrap();
            aria.configurer(&configuration(PRIVEE_A, PUBLIQUE_B, 51820, 51821))
                .unwrap();
            pair.configurer(&configuration(PRIVEE_B, PUBLIQUE_A, 51821, 51820))
                .unwrap();
            let adresse = |a: &str| a.parse::<IpAddr>().unwrap();
            reseau::appliquer(
                aria.luid(),
                GUID_CARTE,
                &reseau::Reglage {
                    adresses: vec![(adresse("10.99.0.1"), 32), (adresse("fd99::1"), 128)],
                    dns: vec![adresse("127.0.0.1"), adresse("::1")],
                },
            )
            .unwrap();
            aria.monter(true).unwrap();
            pair.monter(true).unwrap();

            let limite = Instant::now() + Duration::from_secs(20);
            while aria.etat().unwrap().poignee_de_main.is_none() && Instant::now() < limite {
                std::thread::sleep(Duration::from_millis(300));
            }
            assert!(
                aria.etat().unwrap().poignee_de_main.is_some(),
                "pas de poignée de main"
            );

            let routes = powershell(
                "(Get-NetRoute -InterfaceAlias Aria | Where-Object { $_.DestinationPrefix -in '0.0.0.0/0', '::/0' }).DestinationPrefix -join ' '",
            );
            println!("routes par défaut : {routes}");
            assert!(
                routes.contains("0.0.0.0/0") && routes.contains("::/0"),
                "{routes}"
            );
            // Relus par l'API de Windows : `Get-NetIPInterface` rend la métrique 0 vide.
            for ipv6 in [false, true] {
                let lu = reseau::relire(aria.luid(), ipv6);
                println!("IPv6 {ipv6} : MTU, métrique, métrique automatique = {lu:?}");
                assert_eq!(lu, Some((reseau::MTU, 0, false)));
            }
            let dns =
                powershell("(Get-DnsClientServerAddress -InterfaceAlias Aria).ServerAddresses -join ' '");
            println!("DNS : {dns}");
            assert!(dns.contains("127.0.0.1") && dns.contains("::1"), "{dns}");
        }
        assert_eq!(
            powershell("@(Get-NetAdapter -Name Aria, 'Essai-B' -ErrorAction SilentlyContinue).Count"),
            "0"
        );
        assert!(pilote.retirer(), "le pilote reste");
    }
}
