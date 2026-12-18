//! Les réglages réseau de la carte du tunnel, par les API de Windows : ses adresses, les routes par défaut des deux
//! familles (même sans adresse IPv6 : l'IPv6 entre alors dans le tunnel au lieu de fuir), la métrique, le MTU et le
//! DNS. Tout disparaît avec la carte.

use std::net::IpAddr;

use windows::Win32::Foundation::{ERROR_OBJECT_ALREADY_EXISTS, WIN32_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{
    CreateIpForwardEntry2, CreateUnicastIpAddressEntry, DNS_INTERFACE_SETTINGS,
    DNS_INTERFACE_SETTINGS_VERSION1, DNS_SETTING_IPV6, DNS_SETTING_NAMESERVER, DeleteUnicastIpAddressEntry,
    GetIpInterfaceEntry, InitializeIpForwardEntry, InitializeIpInterfaceEntry,
    InitializeUnicastIpAddressEntry, MIB_IPFORWARD_ROW2, MIB_IPINTERFACE_ROW, MIB_UNICASTIPADDRESS_ROW,
    SetInterfaceDnsSettings, SetIpInterfaceEntry,
};
use windows::Win32::NetworkManagement::Ndis::NET_LUID_LH;
use windows::Win32::Networking::WinSock::{
    ADDRESS_FAMILY, AF_INET, AF_INET6, IpDadStatePreferred, RouterDiscoveryDisabled, SOCKADDR_IN,
    SOCKADDR_IN6, SOCKADDR_INET,
};
use windows::core::{GUID, PWSTR};

/// 1500 (Ethernet) moins l'en-tête WireGuard sur IPv6 : la valeur de WireGuard, qui évite la fragmentation.
pub const MTU: u32 = 1420;

/// Ce que la carte reçoit.
pub struct Reglage {
    /// Ses adresses dans le tunnel, avec la longueur de leur préfixe.
    pub adresses: Vec<(IpAddr, u8)>,
    /// Les serveurs DNS à interroger tant que le tunnel tient.
    pub dns: Vec<IpAddr>,
}

fn adresse_windows(adresse: IpAddr) -> SOCKADDR_INET {
    match adresse {
        IpAddr::V4(a) => SOCKADDR_INET {
            Ipv4: SOCKADDR_IN::from(std::net::SocketAddrV4::new(a, 0)),
        },
        IpAddr::V6(a) => SOCKADDR_INET {
            Ipv6: SOCKADDR_IN6::from(std::net::SocketAddrV6::new(a, 0, 0, 0)),
        },
    }
}

/// Ce qui est déjà posé l'est : une bascule repose les mêmes routes et parfois les mêmes adresses.
fn deja_la_compris(code: WIN32_ERROR) -> windows::core::Result<()> {
    if code == ERROR_OBJECT_ALREADY_EXISTS {
        return Ok(());
    }
    code.ok()
}

#[allow(unsafe_code)]
fn poser_adresse(luid: NET_LUID_LH, adresse: IpAddr, longueur: u8) -> Result<(), String> {
    let mut ligne = MIB_UNICASTIPADDRESS_ROW::default();
    // SAFETY : `ligne` est locale ; Windows la remplit de ses valeurs de départ.
    unsafe { InitializeUnicastIpAddressEntry(&raw mut ligne) };
    ligne.InterfaceLuid = luid;
    ligne.Address = adresse_windows(adresse);
    ligne.OnLinkPrefixLength = longueur;
    ligne.DadState = IpDadStatePreferred;
    // SAFETY : la ligne est complète et vit pendant l'appel.
    deja_la_compris(unsafe { CreateUnicastIpAddressEntry(&raw const ligne) })
        .map_err(|e| format!("une adresse du tunnel ne se pose pas : {e}"))
}

/// Retire des adresses posées par [`appliquer`] ; une adresse déjà partie est ignorée.
#[allow(unsafe_code)]
pub fn retirer_adresses(luid: u64, adresses: &[(IpAddr, u8)]) {
    for &(adresse, longueur) in adresses {
        let mut ligne = MIB_UNICASTIPADDRESS_ROW::default();
        // SAFETY : `ligne` est locale ; Windows la remplit de ses valeurs de départ.
        unsafe { InitializeUnicastIpAddressEntry(&raw mut ligne) };
        ligne.InterfaceLuid = NET_LUID_LH { Value: luid };
        ligne.Address = adresse_windows(adresse);
        ligne.OnLinkPrefixLength = longueur;
        // SAFETY : la carte et l'adresse désignent la ligne ; elle vit pendant l'appel.
        let _ = unsafe { DeleteUnicastIpAddressEntry(&raw const ligne) };
    }
}

#[allow(unsafe_code)]
fn poser_route_par_defaut(luid: NET_LUID_LH, nulle: IpAddr) -> Result<(), String> {
    let mut ligne = MIB_IPFORWARD_ROW2::default();
    // SAFETY : `ligne` est locale ; Windows la remplit de ses valeurs de départ.
    unsafe { InitializeIpForwardEntry(&raw mut ligne) };
    ligne.InterfaceLuid = luid;
    ligne.DestinationPrefix.Prefix = adresse_windows(nulle);
    ligne.DestinationPrefix.PrefixLength = 0;
    ligne.NextHop = adresse_windows(nulle);
    ligne.Metric = 0;
    // SAFETY : la ligne est complète et vit pendant l'appel.
    deja_la_compris(unsafe { CreateIpForwardEntry2(&raw const ligne) })
        .map_err(|e| format!("la route du tunnel ne se pose pas : {e}"))
}

/// Les réglages d'une famille d'adresses sur la carte, tels que Windows les rend.
#[allow(unsafe_code)]
fn lire_ligne(luid: NET_LUID_LH, famille: ADDRESS_FAMILY) -> windows::core::Result<MIB_IPINTERFACE_ROW> {
    let mut ligne = MIB_IPINTERFACE_ROW::default();
    // SAFETY : `ligne` est locale ; Windows la remplit de ses valeurs de départ.
    unsafe { InitializeIpInterfaceEntry(&raw mut ligne) };
    ligne.Family = famille;
    ligne.InterfaceLuid = luid;
    // SAFETY : la famille et la carte désignent la ligne à lire.
    unsafe { GetIpInterfaceEntry(&raw mut ligne) }.ok()?;
    Ok(ligne)
}

/// Le MTU, la métrique et le choix automatique d'une famille, relus pour l'essai dans le bac.
#[cfg(test)]
pub fn relire(luid: u64, ipv6: bool) -> Option<(u32, u32, bool)> {
    let famille = if ipv6 { AF_INET6 } else { AF_INET };
    let ligne = lire_ligne(NET_LUID_LH { Value: luid }, famille).ok()?;
    Some((ligne.NlMtu, ligne.Metric, ligne.UseAutomaticMetric))
}

/// Métrique 0 et MTU pour une famille d'adresses. Une famille absente de Windows (IPv6 désactivé) n'a rien à régler.
#[allow(unsafe_code)]
fn regler_famille(luid: NET_LUID_LH, famille: ADDRESS_FAMILY) -> Result<(), String> {
    let mut ligne = match lire_ligne(luid, famille) {
        Ok(ligne) => ligne,
        Err(_) if famille == AF_INET6 => return Ok(()),
        Err(e) => return Err(format!("la carte du tunnel ne se lit pas : {e}")),
    };
    ligne.RouterDiscoveryBehavior = RouterDiscoveryDisabled;
    ligne.DadTransmits = 0;
    ligne.ManagedAddressConfigurationSupported = false;
    ligne.OtherStatefulConfigurationSupported = false;
    ligne.NlMtu = MTU;
    ligne.UseAutomaticMetric = false;
    ligne.Metric = 0;
    // Windows refuse sinon d'écrire une ligne IPv4 qu'il vient de rendre.
    ligne.SitePrefixLength = 0;
    // SAFETY : la ligne vient de Windows, seuls des champs de réglage ont changé.
    unsafe { SetIpInterfaceEntry(&raw mut ligne) }
        .ok()
        .map_err(|e| format!("la métrique et le MTU du tunnel ne se posent pas : {e}"))
}

#[allow(unsafe_code)]
pub fn poser_dns(carte: GUID, serveurs: &[String], ipv6: bool) -> Result<(), String> {
    // Une liste vide n'est pas « ne rien faire » : elle retire les serveurs fixes, et la carte redevient automatique.
    let mut liste: Vec<u16> = serveurs.join(",").encode_utf16().chain(Some(0)).collect();
    let mut reglages = DNS_INTERFACE_SETTINGS {
        Version: DNS_INTERFACE_SETTINGS_VERSION1,
        Flags: u64::from(DNS_SETTING_NAMESERVER | if ipv6 { DNS_SETTING_IPV6 } else { 0 }),
        NameServer: PWSTR(liste.as_mut_ptr()),
        ..Default::default()
    };
    // SAFETY : `reglages` et la liste qu'il désigne vivent pendant l'appel.
    unsafe { SetInterfaceDnsSettings(carte, &raw mut reglages) }
        .ok()
        .map_err(|e| format!("le DNS du tunnel ne se pose pas : {e}"))
}

/// Applique `reglage` à la carte d'identifiant `luid` et `guid` : tout le trafic y passe.
///
/// # Errors
/// Windows refuse un des réglages ; la carte est alors à fermer.
pub fn appliquer(luid: u64, guid: GUID, reglage: &Reglage) -> Result<(), String> {
    let luid = NET_LUID_LH { Value: luid };
    for &(adresse, longueur) in &reglage.adresses {
        poser_adresse(luid, adresse, longueur)?;
    }
    poser_route_par_defaut(luid, IpAddr::from([0, 0, 0, 0]))?;
    poser_route_par_defaut(luid, IpAddr::from([0_u16; 8]))?;
    regler_famille(luid, AF_INET)?;
    regler_famille(luid, AF_INET6)?;
    // La carte du tunnel est neuve : une famille sans serveur dans le profil n'a rien à régler.
    for ipv6 in [false, true] {
        let serveurs: Vec<String> = reglage
            .dns
            .iter()
            .filter(|a| a.is_ipv6() == ipv6)
            .map(ToString::to_string)
            .collect();
        if !serveurs.is_empty() {
            poser_dns(guid, &serveurs, ipv6)?;
        }
    }
    Ok(())
}
