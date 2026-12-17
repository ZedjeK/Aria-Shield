//! La bascule sur le vrai Windows, par ses API : aucune commande PowerShell, donc aucun module qu'un programme du
//! compte pourrait glisser sous les droits du processus élevé.

use ::windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS};
use ::windows::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST, GAA_FLAG_SKIP_UNICAST, GetAdaptersAddresses,
    IF_TYPE_SOFTWARE_LOOPBACK, IF_TYPE_TUNNEL, IP_ADAPTER_ADDRESSES_LH,
};
use ::windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use ::windows::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6};
use ::windows::core::GUID;
use winreg::RegKey;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_SET_VALUE};

use super::{Carte, Systeme};
use crate::tunnel::reseau;

const STRATEGIE: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\DNSClient";
const VALEUR: &str = "DisableSmartNameResolution";
const CARTES_V4: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";
const CARTES_V6: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters\Interfaces";

/// Les serveurs fixes écrits dans le registre pour une carte.
fn fixes(cle: &str, guid: &str) -> Vec<String> {
    let texte: String = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(format!(r"{cle}\{guid}"))
        .and_then(|c| c.get_value("NameServer"))
        .unwrap_or_default();
    texte
        .split([',', ' ', ';'])
        .filter_map(|s| s.parse::<std::net::IpAddr>().ok())
        .map(|a| a.to_string())
        .collect()
}

/// `{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}` vers un GUID ; rien d'autre n'est accepté.
pub fn guid_de(texte: &str) -> Option<GUID> {
    let interieur = texte.strip_prefix('{')?.strip_suffix('}')?;
    let formes = interieur.len() == 36
        && interieur.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        });
    if !formes {
        return None;
    }
    u128::from_str_radix(&interieur.replace('-', ""), 16)
        .ok()
        .map(GUID::from_u128)
}

/// Les cartes en marche, sans la boucle locale, les tunnels de Windows ni les cartes d'Aria.
#[allow(unsafe_code)]
fn lire_cartes() -> Result<Vec<Carte>, String> {
    let drapeaux = GAA_FLAG_SKIP_UNICAST | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
    let mut taille = 32 * 1024_u32;
    let mut tampon: Vec<u64>;
    let mut code;
    let mut essais = 0;
    loop {
        tampon = vec![0; (taille as usize).div_ceil(8)];
        // SAFETY : un tampon aligné sur 8 octets, de la taille annoncée.
        code = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_UNSPEC.0),
                drapeaux,
                None,
                Some(tampon.as_mut_ptr().cast()),
                &raw mut taille,
            )
        };
        essais += 1;
        if code != ERROR_BUFFER_OVERFLOW.0 || essais > 3 {
            break;
        }
    }
    if code != ERROR_SUCCESS.0 {
        return Err(format!("les cartes réseau ne se lisent pas (erreur {code})"));
    }
    let mut cartes = Vec::new();
    let mut courante: *const IP_ADAPTER_ADDRESSES_LH = tampon.as_ptr().cast();
    // SAFETY : la liste chaînée rendue par Windows dans `tampon`, qui vit pendant tout le parcours.
    while let Some(carte) = unsafe { courante.as_ref() } {
        courante = carte.Next;
        if carte.OperStatus != IfOperStatusUp
            || carte.IfType == IF_TYPE_SOFTWARE_LOOPBACK
            || carte.IfType == IF_TYPE_TUNNEL
        {
            continue;
        }
        // SAFETY : deux chaînes terminées par un zéro, dans le même tampon.
        let (guid, nom) = unsafe {
            (
                carte.AdapterName.to_string().unwrap_or_default(),
                carte.FriendlyName.to_string().unwrap_or_default(),
            )
        };
        if guid_de(&guid).is_none() || nom == crate::tunnel::NOM_CARTE || nom.starts_with("Aria-") {
            continue;
        }
        let mut serveurs = Vec::new();
        let mut serveur = carte.FirstDnsServerAddress;
        // SAFETY : la liste des serveurs DNS de la carte, dans le même tampon.
        while let Some(entree) = unsafe { serveur.as_ref() } {
            serveur = entree.Next;
            let adresse = entree.Address.lpSockaddr;
            // SAFETY : Windows garantit une adresse de la famille annoncée.
            let Some(famille) = (unsafe { adresse.as_ref() }).map(|a| a.sa_family) else {
                continue;
            };
            if famille == AF_INET {
                // SAFETY : la famille dit un SOCKADDR_IN.
                let v4 = unsafe { &*adresse.cast::<SOCKADDR_IN>() };
                // SAFETY : lecture des quatre octets de l'union.
                let octets = unsafe { v4.sin_addr.S_un.S_addr }.to_ne_bytes();
                serveurs.push(std::net::Ipv4Addr::from(octets).to_string());
            } else if famille == AF_INET6 {
                // SAFETY : la famille dit un SOCKADDR_IN6.
                let v6 = unsafe { &*adresse.cast::<SOCKADDR_IN6>() };
                // SAFETY : lecture des seize octets de l'union.
                let octets = unsafe { v6.sin6_addr.u.Byte };
                let adresse = std::net::Ipv6Addr::from(octets);
                // Les serveurs « fec0:0:0:ffff:: » que Windows annonce faute de mieux ne sont pas une configuration.
                if adresse.segments()[0] != 0xfec0 {
                    serveurs.push(adresse.to_string());
                }
            }
        }
        cartes.push(Carte {
            statique_v4: fixes(CARTES_V4, &guid),
            statique_v6: fixes(CARTES_V6, &guid),
            guid,
            nom,
            serveurs,
        });
    }
    Ok(cartes)
}

/// Le vrai Windows.
pub struct Windows;

impl Systeme for Windows {
    fn cartes(&self) -> Result<Vec<Carte>, String> {
        lire_cartes()
    }

    fn poser_dns(&self, guid: &str, v4: &[String], v6: &[String]) -> Result<(), String> {
        let identifiant = guid_de(guid).ok_or_else(|| "identifiant de carte invalide".to_owned())?;
        let adresses = |liste: &[String]| -> Result<Vec<String>, String> {
            liste
                .iter()
                .map(|s| {
                    s.parse::<std::net::IpAddr>()
                        .map(|a| a.to_string())
                        .map_err(|_| "adresse DNS invalide".to_owned())
                })
                .collect()
        };
        reseau::poser_dns(identifiant, &adresses(v4)?, false)?;
        // Sur un PC sans IPv6, la famille ne se règle pas : ce n'est une erreur que s'il y avait quelque chose à poser.
        match reseau::poser_dns(identifiant, &adresses(v6)?, true) {
            Err(e) if !v6.is_empty() => Err(e),
            _ => Ok(()),
        }
    }

    fn politique(&self) -> Result<Option<u32>, String> {
        match RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(STRATEGIE)
            .and_then(|c| c.get_value::<u32, _>(VALEUR))
        {
            Ok(valeur) => Ok(Some(valeur)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("stratégie DNS illisible : {e}")),
        }
    }

    fn poser_politique(&self, valeur: Option<u32>) -> Result<(), String> {
        let echec = |e: std::io::Error| format!("stratégie DNS non posée : {e}");
        let racine = RegKey::predef(HKEY_LOCAL_MACHINE);
        match valeur {
            Some(valeur) => {
                let (cle, _) = racine.create_subkey(STRATEGIE).map_err(echec)?;
                cle.set_value(VALEUR, &valeur).map_err(echec)
            }
            None => match racine
                .open_subkey_with_flags(STRATEGIE, KEY_SET_VALUE)
                .and_then(|c| c.delete_value(VALEUR))
            {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(echec(e)),
                _ => Ok(()),
            },
        }
    }

    fn vider_cache(&self) {
        if let Some(system32) = crate::systeme::system32() {
            let _ = crate::systeme::commande(&system32.join("ipconfig.exe"))
                .arg("/flushdns")
                .output();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seul_un_guid_entre_accolades_passe() {
        assert!(guid_de("{6F1C2F4A-0000-4000-8000-00000000000b}").is_some());
        for faux in [
            "",
            "{}",
            "6f1c2f4a-0000-4000-8000-00000000000b",
            "{6f1c2f4a'; calc}",
            r"{..\..\x}",
        ] {
            assert!(guid_de(faux).is_none(), "{faux}");
        }
    }

    /// Le vrai Windows rend son DNS à une carte automatique comme à une carte à serveurs fixes.
    #[test]
    #[ignore = "change le DNS : à jouer dans Windows Sandbox"]
    fn le_dns_d_origine_revient_sur_le_vrai_windows() {
        assert_eq!(std::env::var("USERNAME").as_deref(), Ok("WDAGUtilityAccount"));
        let dossier = tempfile::tempdir().unwrap();
        let mut bascule = super::super::Bascule::new(Windows, dossier.path().join("dns.json"));
        let etat = || -> Vec<(Vec<String>, Vec<String>, Vec<String>)> {
            lire_cartes()
                .unwrap()
                .into_iter()
                .map(|c| (c.statique_v4, c.statique_v6, c.serveurs))
                .collect()
        };
        let fixes = vec!["9.9.9.9".to_owned()];
        for fixe in [Vec::new(), fixes] {
            for carte in lire_cartes().unwrap() {
                Windows.poser_dns(&carte.guid, &fixe, &[]).unwrap();
            }
            std::thread::sleep(std::time::Duration::from_secs(3));
            let avant = etat();
            assert!(!avant.is_empty(), "aucune carte dans le bac");
            assert!(avant.iter().all(|c| c.0 == fixe), "{avant:?}");
            bascule.activer(true).unwrap();
            assert!(lire_cartes().unwrap().iter().all(|c| c.sur_la_boucle(true)));
            bascule.restaurer().unwrap();
            std::thread::sleep(std::time::Duration::from_secs(3));
            println!("origine {avant:?}");
            println!("rendu   {:?}", etat());
            assert_eq!(etat(), avant);
        }
    }

    #[test]
    fn les_cartes_de_ce_pc_se_lisent_sans_droits() {
        let cartes = lire_cartes().unwrap();
        for carte in cartes {
            assert!(guid_de(&carte.guid).is_some(), "{}", carte.guid);
        }
    }
}
