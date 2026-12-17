//! WireGuardNT : la DLL officielle de WireGuard LLC, chargée par son chemin complet après contrôle de son empreinte.
//! Seules les fonctions de `wireguard.h` servent, comme sa licence le demande. Les dispositions mémoire sont celles de
//! cet en-tête : une interface (80 octets), un pair (136), puis ses adresses autorisées (24 chacune).

use std::ffi::c_void;
use std::net::SocketAddr;
use std::os::windows::ffi::OsStrExt;
#[cfg(test)]
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(test)]
use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{GetLastError, HMODULE};
use windows::Win32::System::LibraryLoader::GetProcAddress;
#[cfg(test)]
use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
#[cfg(test)]
use windows::core::PCWSTR;
use windows::core::{GUID, PCSTR};

/// Le nom du fichier livré à côté de l'exe (décision 0020).
pub const NOM_DLL: &str = "wireguard.dll";
/// L'empreinte SHA-256 de `wireguard.dll` 1.1 (amd64), la même que celle de la 0.12.
pub const EMPREINTE: &str = "b1b85e072c45d81358be29d94c599dc76652f912be8c0f0a41e2d5d89a6461d3";

const TAILLE_INTERFACE: usize = 80;
const TAILLE_PAIR: usize = 136;
const TAILLE_ADRESSE: usize = 24;
const AF_INET: u16 = 2;
const AF_INET6: u16 = 23;
/// Interface : clé privée, port d'écoute, et les pairs d'avant retirés.
const DRAPEAUX_INTERFACE: u32 = 2 | 4 | 8;
/// Pair : clé publique, entretien, adresse, et ses adresses autorisées remplacées.
const DRAPEAUX_PAIR: u32 = 1 | 4 | 8 | 32;
const AVEC_CLE_PARTAGEE: u32 = 2;
/// Le temps entre le 1er janvier 1601 (FILETIME) et le 1er janvier 1970, en centaines de nanosecondes.
const DE_1601_A_1970: u64 = 116_444_736_000_000_000;

/// Le serveur d'un profil. Ni `Debug` ni affichage : une clé partagée est secrète.
pub struct Serveur {
    pub cle_publique: [u8; 32],
    pub cle_partagee: Option<[u8; 32]>,
    pub adresse: SocketAddr,
    pub entretien: u16,
}

/// Ce que la carte reçoit : tout le trafic (`0.0.0.0/0` et `::/0`) va au serveur.
pub struct Configuration {
    pub cle_privee: [u8; 32],
    pub port_ecoute: u16,
    pub serveur: Serveur,
}

/// Écrit `valeur` à partir de `rang`. Les rangs sont des constantes de ce module : ils tiennent dans le tampon.
fn poser(tampon: &mut [u8], rang: usize, valeur: &[u8]) {
    if let Some(cible) = tampon.get_mut(rang..rang + valeur.len()) {
        cible.copy_from_slice(valeur);
    }
}

impl Configuration {
    /// La configuration telle que la DLL la lit.
    #[must_use]
    fn octets(&self) -> Vec<u8> {
        let pair = TAILLE_INTERFACE;
        let adresses = pair + TAILLE_PAIR;
        let mut t = vec![0_u8; adresses + 2 * TAILLE_ADRESSE];
        poser(&mut t, 0, &DRAPEAUX_INTERFACE.to_le_bytes());
        poser(&mut t, 4, &self.port_ecoute.to_le_bytes());
        poser(&mut t, 6, &self.cle_privee);
        poser(&mut t, 72, &1_u32.to_le_bytes());

        let serveur = &self.serveur;
        let partagee = serveur.cle_partagee.map_or(0, |_| AVEC_CLE_PARTAGEE);
        poser(&mut t, pair, &(DRAPEAUX_PAIR | partagee).to_le_bytes());
        poser(&mut t, pair + 8, &serveur.cle_publique);
        if let Some(cle) = &serveur.cle_partagee {
            poser(&mut t, pair + 40, cle);
        }
        poser(&mut t, pair + 72, &serveur.entretien.to_le_bytes());
        // SOCKADDR_INET : la famille, le port dans l'ordre du réseau, puis l'adresse.
        poser(&mut t, pair + 78, &serveur.adresse.port().to_be_bytes());
        match serveur.adresse {
            SocketAddr::V4(a) => {
                poser(&mut t, pair + 76, &AF_INET.to_le_bytes());
                poser(&mut t, pair + 80, &a.ip().octets());
            }
            SocketAddr::V6(a) => {
                poser(&mut t, pair + 76, &AF_INET6.to_le_bytes());
                poser(&mut t, pair + 84, &a.ip().octets());
            }
        }
        poser(&mut t, pair + 128, &2_u32.to_le_bytes());

        // Tunnel complet imposé : une adresse de longueur 0 par famille.
        poser(&mut t, adresses + 16, &AF_INET.to_le_bytes());
        poser(&mut t, adresses + TAILLE_ADRESSE + 16, &AF_INET6.to_le_bytes());
        t
    }
}

/// Ce que la carte dit de son tunnel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Etat {
    /// Depuis quand date la dernière poignée de main ; rien tant qu'il n'y en a pas eu.
    pub poignee_de_main: Option<Duration>,
    pub recus: u64,
    pub envoyes: u64,
}

fn entier(tampon: &[u8], rang: usize) -> u64 {
    tampon
        .get(rang..rang + 8)
        .and_then(|o| o.try_into().ok())
        .map_or(0, u64::from_le_bytes)
}

/// Lit l'état du premier pair dans une configuration rendue par la DLL.
fn lire_etat(tampon: &[u8], maintenant: SystemTime) -> Etat {
    let pair = TAILLE_INTERFACE;
    if tampon.get(72..76).is_none_or(|n| n == [0, 0, 0, 0]) {
        return Etat::default();
    }
    let filetime = entier(tampon, pair + 120);
    let poignee_de_main = (filetime > DE_1601_A_1970).then(|| {
        let depuis_1970 = Duration::from_nanos((filetime - DE_1601_A_1970).saturating_mul(100));
        maintenant
            .duration_since(UNIX_EPOCH + depuis_1970)
            .unwrap_or_default()
    });
    Etat {
        poignee_de_main,
        envoyes: entier(tampon, pair + 104),
        recus: entier(tampon, pair + 112),
    }
}

type Creer = unsafe extern "system" fn(*const u16, *const u16, *const GUID) -> *mut c_void;
type Ouvrir = unsafe extern "system" fn(*const u16) -> *mut c_void;
type Fermer = unsafe extern "system" fn(*mut c_void);
type RetirerPilote = unsafe extern "system" fn() -> i32;
type Configurer = unsafe extern "system" fn(*mut c_void, *const u64, u32) -> i32;
type Lire = unsafe extern "system" fn(*mut c_void, *mut u64, *mut u32) -> i32;
type Monter = unsafe extern "system" fn(*mut c_void, u32) -> i32;
type Luid = unsafe extern "system" fn(*mut c_void, *mut u64);

/// La DLL chargée et les fonctions qui servent.
pub struct Pilote {
    creer: Creer,
    ouvrir: Ouvrir,
    fermer: Fermer,
    retirer_pilote: RetirerPilote,
    configurer: Configurer,
    lire: Lire,
    monter: Monter,
    luid: Luid,
}

fn large(texte: &std::ffi::OsStr) -> Vec<u16> {
    texte.encode_wide().chain(Some(0)).collect()
}

fn echec(quoi: &str) -> String {
    // SAFETY : lecture du code d'erreur du fil, sans argument.
    #[allow(unsafe_code)]
    let code = unsafe { GetLastError() };
    format!("{quoi} (erreur {})", code.0)
}

/// Cherche une fonction de la DLL.
///
/// # Safety
/// `F` doit être le type de pointeur de fonction que `wireguard.h` donne à `nom`.
#[allow(unsafe_code)]
unsafe fn fonction<F: Copy>(module: HMODULE, nom: &[u8]) -> Result<F, String> {
    // SAFETY : `nom` se termine par un zéro (chaînes littérales de ce module) et `module` est chargé.
    let adresse = unsafe { GetProcAddress(module, PCSTR(nom.as_ptr())) }
        .ok_or_else(|| "wireguard.dll ne donne pas les fonctions attendues".to_owned())?;
    // SAFETY : un pointeur de fonction vers un autre, de même taille ; l'appelant répond de la signature.
    Ok(unsafe { std::mem::transmute_copy(&adresse) })
}

impl Pilote {
    /// Charge la DLL livrée avec l'appli. Le socle vérifie que l'exe tourne depuis son dossier réservé aux
    /// administrateurs et que le fichier a l'empreinte déclarée (décision 0020).
    ///
    /// # Errors
    /// L'appli n'est pas installée, le fichier manque ou diffère, ou Windows refuse de le charger.
    pub fn charger_livree() -> Result<Self, String> {
        let module = aria_coeur::droits::charger_dll_livree(NOM_DLL)?;
        Self::depuis(HMODULE(module))
    }

    /// Pour les essais dans Windows Sandbox : la DLL `chemin`, après contrôle de son empreinte.
    #[cfg(test)]
    #[allow(unsafe_code)]
    pub fn charger(chemin: &Path) -> Result<Self, String> {
        let contenu = std::fs::read(chemin).map_err(|e| format!("wireguard.dll ne se lit pas : {e}"))?;
        let empreinte: String = Sha256::digest(&contenu)
            .iter()
            .map(|o| format!("{o:02x}"))
            .collect();
        if empreinte != EMPREINTE {
            return Err("wireguard.dll n'a pas l'empreinte attendue : réinstalle l'appli".to_owned());
        }
        let nom = large(chemin.as_os_str());
        // SAFETY : `nom` se termine par un zéro ; ses dépendances ne sont cherchées que dans System32.
        let module = unsafe { LoadLibraryExW(PCWSTR(nom.as_ptr()), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
            .map_err(|e| format!("le pilote WireGuard ne se charge pas : {e}"))?;
        Self::depuis(module)
    }

    /// Relève les fonctions d'une DLL chargée. Elle reste en mémoire jusqu'à la fin du processus.
    #[allow(unsafe_code)]
    fn depuis(module: HMODULE) -> Result<Self, String> {
        // SAFETY : chaque type est la signature de `wireguard.h` pour le nom demandé.
        unsafe {
            Ok(Self {
                creer: fonction::<Creer>(module, b"WireGuardCreateAdapter\0")?,
                ouvrir: fonction::<Ouvrir>(module, b"WireGuardOpenAdapter\0")?,
                fermer: fonction::<Fermer>(module, b"WireGuardCloseAdapter\0")?,
                retirer_pilote: fonction::<RetirerPilote>(module, b"WireGuardDeleteDriver\0")?,
                configurer: fonction::<Configurer>(module, b"WireGuardSetConfiguration\0")?,
                lire: fonction::<Lire>(module, b"WireGuardGetConfiguration\0")?,
                monter: fonction::<Monter>(module, b"WireGuardSetAdapterState\0")?,
                luid: fonction::<Luid>(module, b"WireGuardGetAdapterLUID\0")?,
            })
        }
    }

    /// Crée la carte `nom`, sous l'identifiant `guid`. Une carte du même nom restée d'un lancement interrompu est
    /// fermée d'abord.
    ///
    /// # Errors
    /// Le pilote refuse (droits administrateur absents, pilote bloqué).
    #[allow(unsafe_code)]
    pub fn creer_carte(&self, nom: &str, guid: &GUID) -> Result<Carte<'_>, String> {
        let nom = large(nom.as_ref());
        let genre = large("Aria Shield".as_ref());
        // SAFETY : les deux chaînes se terminent par un zéro et `guid` vit pendant l'appel.
        let creer = || unsafe { (self.creer)(nom.as_ptr(), genre.as_ptr(), guid) };
        let mut poignee = creer();
        if poignee.is_null() {
            // SAFETY : même chaîne ; une carte trouvée est aussitôt fermée.
            let orpheline = unsafe { (self.ouvrir)(nom.as_ptr()) };
            if !orpheline.is_null() {
                // SAFETY : poignée rendue par la DLL, fermée une seule fois.
                unsafe { (self.fermer)(orpheline) };
                poignee = creer();
            }
        }
        if poignee.is_null() {
            return Err(echec("la carte du tunnel n'a pas pu être créée"));
        }
        Ok(Carte {
            pilote: self,
            poignee,
        })
    }

    /// Retire le pilote de Windows s'il ne sert plus à personne.
    #[allow(unsafe_code)]
    pub fn retirer(&self) -> bool {
        // SAFETY : sans argument.
        unsafe { (self.retirer_pilote)() != 0 }
    }
}

/// Une carte réseau du tunnel, retirée quand elle tombe.
pub struct Carte<'p> {
    pilote: &'p Pilote,
    poignee: *mut c_void,
}

// SAFETY : la poignée d'une carte appartient au processus, pas au fil qui l'a créée ; une seule valeur la tient.
#[allow(unsafe_code)]
unsafe impl Send for Carte<'_> {}

impl Carte<'_> {
    /// Donne au pilote les clés et le serveur.
    ///
    /// # Errors
    /// Le pilote refuse la configuration.
    #[allow(unsafe_code)]
    pub fn configurer(&self, configuration: &Configuration) -> Result<(), String> {
        let octets = configuration.octets();
        // La DLL attend un tampon aligné sur 8 octets.
        let mots: Vec<u64> = octets
            .chunks(8)
            .map(|morceau| {
                let mut huit = [0_u8; 8];
                poser(&mut huit, 0, morceau);
                u64::from_le_bytes(huit)
            })
            .collect();
        let taille = u32::try_from(octets.len()).map_err(|_| "configuration trop longue".to_owned())?;
        // SAFETY : `mots` porte au moins `taille` octets et vit pendant l'appel.
        if unsafe { (self.pilote.configurer)(self.poignee, mots.as_ptr(), taille) } == 0 {
            return Err(echec("le pilote a refusé la configuration du tunnel"));
        }
        Ok(())
    }

    /// Allume ou éteint la carte.
    ///
    /// # Errors
    /// Le pilote refuse.
    #[allow(unsafe_code)]
    pub fn monter(&self, allumee: bool) -> Result<(), String> {
        // SAFETY : poignée valide ; 0 éteint, 1 allume.
        if unsafe { (self.pilote.monter)(self.poignee, u32::from(allumee)) } == 0 {
            return Err(echec("la carte du tunnel n'a pas pu changer d'état"));
        }
        Ok(())
    }

    /// L'état du tunnel.
    ///
    /// # Errors
    /// Le pilote ne répond pas.
    #[allow(unsafe_code)]
    pub fn etat(&self) -> Result<Etat, String> {
        let mut mots = [0_u64; 128];
        let mut taille = u32::try_from(size_of_val(&mots)).unwrap_or(0);
        // SAFETY : `mots` est local et sa taille en octets est donnée avec lui.
        if unsafe { (self.pilote.lire)(self.poignee, mots.as_mut_ptr(), &raw mut taille) } == 0 {
            return Err(echec("l'état du tunnel ne se lit pas"));
        }
        let octets: Vec<u8> = mots.iter().flat_map(|m| m.to_le_bytes()).collect();
        Ok(lire_etat(&octets, SystemTime::now()))
    }

    /// L'identifiant de la carte pour les réglages réseau de Windows.
    #[must_use]
    #[allow(unsafe_code)]
    pub fn luid(&self) -> u64 {
        let mut luid = 0;
        // SAFETY : la DLL écrit un NET_LUID (64 bits) dans la variable locale.
        unsafe { (self.pilote.luid)(self.poignee, &raw mut luid) };
        luid
    }
}

impl Drop for Carte<'_> {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY : poignée rendue par la DLL, fermée une seule fois.
        unsafe { (self.pilote.fermer)(self.poignee) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configuration(adresse: &str, partagee: bool) -> Configuration {
        Configuration {
            cle_privee: [1; 32],
            port_ecoute: 51820,
            serveur: Serveur {
                cle_publique: [2; 32],
                cle_partagee: partagee.then_some([3; 32]),
                adresse: adresse.parse().unwrap(),
                entretien: 25,
            },
        }
    }

    #[test]
    fn la_configuration_suit_les_dispositions_de_wireguard_h() {
        let o = configuration("203.0.113.10:51820", true).octets();
        assert_eq!(o.len(), 80 + 136 + 2 * 24);
        assert_eq!(&o[0..4], &14_u32.to_le_bytes());
        assert_eq!(&o[6..38], &[1; 32]);
        assert_eq!(&o[72..76], &1_u32.to_le_bytes());
        assert_eq!(&o[80..84], &47_u32.to_le_bytes());
        assert_eq!(&o[88..120], &[2; 32]);
        assert_eq!(&o[120..152], &[3; 32]);
        assert_eq!(&o[156..164], &[2, 0, 0xCA, 0x6C, 203, 0, 113, 10]);
        assert_eq!(&o[208..212], &2_u32.to_le_bytes());
        // Les deux adresses autorisées : tout l'IPv4, puis tout l'IPv6.
        assert_eq!(&o[232..235], &[2, 0, 0]);
        assert_eq!(&o[256..259], &[23, 0, 0]);
    }

    #[test]
    fn sans_cle_partagee_le_drapeau_tombe_et_un_serveur_ipv6_se_pose() {
        let o = configuration("[2001:db8::1]:443", false).octets();
        assert_eq!(&o[80..84], &45_u32.to_le_bytes());
        assert_eq!(&o[120..152], &[0; 32]);
        assert_eq!(&o[156..158], &[23, 0]);
        assert_eq!(&o[164..168], &[0x20, 0x01, 0x0d, 0xb8]);
    }

    #[test]
    fn l_etat_se_lit_dans_le_premier_pair() {
        let mut o = configuration("203.0.113.10:51820", false).octets();
        let maintenant = UNIX_EPOCH + Duration::from_secs(1_000_000);
        assert_eq!(lire_etat(&o, maintenant).poignee_de_main, None);
        let filetime = DE_1601_A_1970 + (1_000_000 - 12) * 10_000_000;
        poser(&mut o, 80 + 104, &7_u64.to_le_bytes());
        poser(&mut o, 80 + 112, &9_u64.to_le_bytes());
        poser(&mut o, 80 + 120, &filetime.to_le_bytes());
        let etat = lire_etat(&o, maintenant);
        assert_eq!(etat.poignee_de_main, Some(Duration::from_secs(12)));
        assert_eq!((etat.envoyes, etat.recus), (7, 9));
    }

    #[test]
    fn la_dll_livree_a_l_empreinte_declaree() {
        let empreinte: String = Sha256::digest(include_bytes!("../../pilote/wireguard.dll"))
            .iter()
            .map(|o| format!("{o:02x}"))
            .collect();
        assert_eq!(empreinte, EMPREINTE);
    }

    #[test]
    fn une_dll_qui_n_est_pas_la_bonne_ne_se_charge_pas() {
        let faux = std::env::temp_dir().join(format!("aria-shield-faux-{}.dll", std::process::id()));
        std::fs::write(&faux, b"pas wireguard").unwrap();
        let refus = Pilote::charger(&faux).err().unwrap();
        std::fs::remove_file(&faux).unwrap();
        assert!(refus.contains("empreinte"), "{refus}");
    }
}
