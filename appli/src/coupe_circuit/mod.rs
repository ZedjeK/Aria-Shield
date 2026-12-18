//! Le kill switch : les règles de [`regles`], posées d'un bloc dans une session WFP **dynamique**. Windows les retire
//! dès que la session se ferme, plantage compris. Le verrou au démarrage, qui persiste, est une autre affaire. Demande
//! les droits administrateur : il tourne dans le processus élevé.

pub mod regles;
pub mod verrou;

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;

use windows::Win32::Foundation::{HANDLE, HLOCAL, LocalFree};
use windows::Win32::NetworkManagement::WindowsFilteringPlatform as wfp;
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::PSECURITY_DESCRIPTOR;
use windows::Win32::System::Rpc::RPC_C_AUTHN_WINNT;
use windows::Win32::System::Threading::INFINITE;
use windows::core::{GUID, PCWSTR, PWSTR};

use regles::{Condition, Couche, Regle};

/// Une erreur du pare-feu, avec ce qui l'a provoquée.
fn verifier(code: u32, quoi: &str) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!(
            "le pare-feu de Windows a refusé {quoi} (erreur {code:#010x})"
        ))
    }
}

fn large(texte: &str) -> Vec<u16> {
    texte.encode_utf16().chain(Some(0)).collect()
}

/// Un nom et une description, tels que WFP les lit.
fn libelle(nom: &mut Vec<u16>) -> wfp::FWPM_DISPLAY_DATA0 {
    wfp::FWPM_DISPLAY_DATA0 {
        name: PWSTR(nom.as_mut_ptr()),
        description: PWSTR::null(),
    }
}

/// Ce qui désigne l'appli élevée : lu une fois, puis prêté à chaque filtre qui en a besoin.
struct Identite {
    /// Rendu par `FwpmGetAppIdFromFileName0`, à libérer par `FwpmFreeMemory0`.
    application: *mut wfp::FWP_BYTE_BLOB,
    /// Un descripteur de sécurité qui ne désigne que les administrateurs : l'interface, qui tourne sans droits, est
    /// le même exe sous le même compte, et ne doit pas sortir hors du tunnel.
    compte: PSECURITY_DESCRIPTOR,
    taille: u32,
}

impl Identite {
    #[allow(unsafe_code)]
    fn courante() -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| format!("l'exe de l'appli est introuvable : {e}"))?;
        let chemin: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
        // FWP_ACTRL_MATCH_FILTER (0x1) pour le groupe Administrateurs : dans un jeton sans droits, ce groupe
        // n'autorise rien.
        let sddl = large("D:(A;;CC;;;BA)");
        let mut identite = Self {
            application: std::ptr::null_mut(),
            compte: PSECURITY_DESCRIPTOR::default(),
            taille: 0,
        };
        // SAFETY : la chaîne se termine par un zéro ; le descripteur alloué par Windows est libéré par `Drop`.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl.as_ptr()),
                SDDL_REVISION_1,
                &raw mut identite.compte,
                Some(&raw mut identite.taille),
            )
        }
        .map_err(|e| format!("le groupe des administrateurs ne se décrit pas : {e}"))?;
        // SAFETY : le chemin se termine par un zéro ; le bloc alloué est libéré par `Drop`.
        let code =
            unsafe { wfp::FwpmGetAppIdFromFileName0(PCWSTR(chemin.as_ptr()), &raw mut identite.application) };
        verifier(code, "l'identifiant de l'appli")?;
        Ok(identite)
    }
}

impl Drop for Identite {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY : les deux blocs viennent de Windows et ne sont libérés qu'ici.
        unsafe {
            if !self.application.is_null() {
                wfp::FwpmFreeMemory0((&raw mut self.application).cast::<*mut c_void>());
            }
            if !self.compte.0.is_null() {
                LocalFree(Some(HLOCAL(self.compte.0)));
            }
        }
    }
}

/// Les valeurs que les conditions d'un filtre désignent par pointeur : elles vivent jusqu'à sa pose.
// Les `Box` sont nécessaires : les conditions gardent des pointeurs sur ces valeurs, qu'une liste qui grandit
// déplacerait.
#[allow(clippy::vec_box)]
#[derive(Default)]
struct Reserve {
    entiers: Vec<Box<u64>>,
    adresses: Vec<Box<wfp::FWP_BYTE_ARRAY16>>,
    prefixes: Vec<Box<wfp::FWP_V6_ADDR_AND_MASK>>,
    blocs: Vec<Box<wfp::FWP_BYTE_BLOB>>,
}

fn garder<T>(liste: &mut Vec<Box<T>>, valeur: T) -> *mut T {
    liste.push(Box::new(valeur));
    liste.last_mut().map_or(std::ptr::null_mut(), |b| &raw mut **b)
}

impl Reserve {
    /// La condition telle que WFP la lit.
    fn traduire(&mut self, condition: Condition, identite: &Identite) -> wfp::FWPM_FILTER_CONDITION0 {
        use wfp::{FWP_CONDITION_VALUE0, FWP_CONDITION_VALUE0_0 as Valeur};
        let mut egal = wfp::FWP_MATCH_EQUAL;
        let (champ, genre, valeur) = match condition {
            Condition::Application => (
                wfp::FWPM_CONDITION_ALE_APP_ID,
                wfp::FWP_BYTE_BLOB_TYPE,
                Valeur {
                    byteBlob: identite.application,
                },
            ),
            Condition::Administrateur => (
                wfp::FWPM_CONDITION_ALE_USER_ID,
                wfp::FWP_SECURITY_DESCRIPTOR_TYPE,
                Valeur {
                    sd: garder(
                        &mut self.blocs,
                        wfp::FWP_BYTE_BLOB {
                            size: identite.taille,
                            data: identite.compte.0.cast(),
                        },
                    ),
                },
            ),
            Condition::Boucle => {
                egal = wfp::FWP_MATCH_FLAGS_ALL_SET;
                (
                    wfp::FWPM_CONDITION_FLAGS,
                    wfp::FWP_UINT32,
                    Valeur {
                        uint32: wfp::FWP_CONDITION_FLAG_IS_LOOPBACK,
                    },
                )
            }
            Condition::Carte(luid) => (
                wfp::FWPM_CONDITION_IP_LOCAL_INTERFACE,
                wfp::FWP_UINT64,
                Valeur {
                    uint64: garder(&mut self.entiers, luid),
                },
            ),
            Condition::Protocole(p) => (
                wfp::FWPM_CONDITION_IP_PROTOCOL,
                wfp::FWP_UINT8,
                Valeur { uint8: p },
            ),
            Condition::PortLocal(p) => (
                wfp::FWPM_CONDITION_IP_LOCAL_PORT,
                wfp::FWP_UINT16,
                Valeur { uint16: p },
            ),
            Condition::PortDistant(p) => (
                wfp::FWPM_CONDITION_IP_REMOTE_PORT,
                wfp::FWP_UINT16,
                Valeur { uint16: p },
            ),
            Condition::AdresseDistanteV4(a) => (
                wfp::FWPM_CONDITION_IP_REMOTE_ADDRESS,
                wfp::FWP_UINT32,
                Valeur { uint32: a },
            ),
            Condition::AdresseDistanteV6(a) => (
                wfp::FWPM_CONDITION_IP_REMOTE_ADDRESS,
                wfp::FWP_BYTE_ARRAY16_TYPE,
                Valeur {
                    byteArray16: garder(&mut self.adresses, wfp::FWP_BYTE_ARRAY16 { byteArray16: a }),
                },
            ),
            Condition::PrefixeDistantV6(addr, longueur) => (
                wfp::FWPM_CONDITION_IP_REMOTE_ADDRESS,
                wfp::FWP_V6_ADDR_MASK,
                Valeur {
                    v6AddrMask: garder(
                        &mut self.prefixes,
                        wfp::FWP_V6_ADDR_AND_MASK {
                            addr,
                            prefixLength: longueur,
                        },
                    ),
                },
            ),
            Condition::PrefixeLocalV6(addr, longueur) => (
                wfp::FWPM_CONDITION_IP_LOCAL_ADDRESS,
                wfp::FWP_V6_ADDR_MASK,
                Valeur {
                    v6AddrMask: garder(
                        &mut self.prefixes,
                        wfp::FWP_V6_ADDR_AND_MASK {
                            addr,
                            prefixLength: longueur,
                        },
                    ),
                },
            ),
        };
        wfp::FWPM_FILTER_CONDITION0 {
            fieldKey: champ,
            matchType: egal,
            conditionValue: FWP_CONDITION_VALUE0 {
                r#type: genre,
                Anonymous: valeur,
            },
        }
    }
}

#[allow(unsafe_code)]
fn poser_filtre(
    moteur: HANDLE,
    mut fournisseur: GUID,
    sous_couche: GUID,
    regle: &Regle,
    identite: &Identite,
    // La clé d'un filtre persistant, pour le retrouver ; rien pour un filtre de session.
    persistant: Option<GUID>,
) -> Result<(), String> {
    let mut reserve = Reserve::default();
    let mut conditions: Vec<_> = regle
        .conditions
        .iter()
        .map(|&c| reserve.traduire(c, identite))
        .collect();
    let mut nom = large(regle.nom);
    let filtre = wfp::FWPM_FILTER0 {
        displayData: libelle(&mut nom),
        flags: {
            let dur = if regle.dure {
                wfp::FWPM_FILTER_FLAG_CLEAR_ACTION_RIGHT
            } else {
                wfp::FWPM_FILTER_FLAG_NONE
            };
            persistant.map_or(dur, |_| dur | wfp::FWPM_FILTER_FLAG_PERSISTENT)
        },
        filterKey: persistant.unwrap_or_default(),
        providerKey: &raw mut fournisseur,
        layerKey: match regle.couche {
            Couche::SortieV4 => wfp::FWPM_LAYER_ALE_AUTH_CONNECT_V4,
            Couche::EntreeV4 => wfp::FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4,
            Couche::SortieV6 => wfp::FWPM_LAYER_ALE_AUTH_CONNECT_V6,
            Couche::EntreeV6 => wfp::FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6,
        },
        subLayerKey: sous_couche,
        weight: wfp::FWP_VALUE0 {
            r#type: wfp::FWP_UINT8,
            Anonymous: wfp::FWP_VALUE0_0 { uint8: regle.poids },
        },
        numFilterConditions: u32::try_from(conditions.len()).unwrap_or(0),
        filterCondition: conditions.as_mut_ptr(),
        action: wfp::FWPM_ACTION0 {
            r#type: if regle.permet {
                wfp::FWP_ACTION_PERMIT
            } else {
                wfp::FWP_ACTION_BLOCK
            },
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY : le filtre, ses conditions, leurs valeurs (`reserve`, `identite`) et son nom vivent pendant l'appel.
    let code = unsafe { wfp::FwpmFilterAdd0(moteur, &raw const filtre, None, None) };
    verifier(code, regle.nom)
}

/// Le fournisseur, la sous-couche de poids maximal, puis tous les filtres.
#[allow(unsafe_code)]
fn poser_tout(moteur: HANDLE, regles: &[Regle], identite: &Identite) -> Result<(), String> {
    let neuf = || GUID::new().map_err(|e| format!("Windows ne tire pas d'identifiant : {e}"));
    let (mut cle_fournisseur, cle_sous_couche) = (neuf()?, neuf()?);
    let mut nom = large("Aria Shield : kill switch");
    let fournisseur = wfp::FWPM_PROVIDER0 {
        providerKey: cle_fournisseur,
        displayData: libelle(&mut nom),
        ..Default::default()
    };
    // SAFETY : la structure et son nom vivent pendant l'appel.
    verifier(
        unsafe { wfp::FwpmProviderAdd0(moteur, &raw const fournisseur, None) },
        "le fournisseur",
    )?;
    let sous_couche = wfp::FWPM_SUBLAYER0 {
        subLayerKey: cle_sous_couche,
        displayData: libelle(&mut nom),
        providerKey: &raw mut cle_fournisseur,
        weight: u16::MAX,
        ..Default::default()
    };
    // SAFETY : la structure, son nom et la clé du fournisseur vivent pendant l'appel.
    verifier(
        unsafe { wfp::FwpmSubLayerAdd0(moteur, &raw const sous_couche, None) },
        "la sous-couche",
    )?;
    regles
        .iter()
        .try_for_each(|r| poser_filtre(moteur, cle_fournisseur, cle_sous_couche, r, identite, None))
}

/// Le kill switch posé. Le laisser tomber le retire ; la mort du processus aussi.
pub struct CoupeCircuit {
    moteur: HANDLE,
}

// SAFETY : une session WFP appartient au processus, pas au fil qui l'a ouverte ; une seule valeur la tient.
#[allow(unsafe_code)]
unsafe impl Send for CoupeCircuit {}

impl CoupeCircuit {
    /// Ouvre la session dynamique.
    #[allow(unsafe_code)]
    fn ouvrir() -> Result<Self, String> {
        let session = wfp::FWPM_SESSION0 {
            flags: wfp::FWPM_SESSION_FLAG_DYNAMIC,
            txnWaitTimeoutInMSec: INFINITE,
            ..Default::default()
        };
        let mut moteur = HANDLE::default();
        // SAFETY : ni serveur ni identité ; `session` et `moteur` sont locaux.
        let code = unsafe {
            wfp::FwpmEngineOpen0(
                PCWSTR::null(),
                RPC_C_AUTHN_WINNT,
                None,
                Some(&raw const session),
                &raw mut moteur,
            )
        };
        verifier(code, "l'ouverture d'une session (droits administrateur ?)")?;
        Ok(Self { moteur })
    }

    /// Pose les filtres dans une transaction ; `valider` faux : la joue puis l'annule, sans rien laisser.
    #[allow(unsafe_code)]
    fn poser(&self, carte: u64, sous_verrou: bool, valider: bool) -> Result<(), String> {
        let identite = Identite::courante()?;
        // SAFETY : la session est ouverte.
        verifier(
            unsafe { wfp::FwpmTransactionBegin0(self.moteur, 0) },
            "la transaction",
        )?;
        let pose = poser_tout(self.moteur, &regles::regles(carte, sous_verrou), &identite);
        if pose.is_ok() && valider {
            // SAFETY : la transaction ouverte ci-dessus.
            return verifier(
                unsafe { wfp::FwpmTransactionCommit0(self.moteur) },
                "la validation",
            );
        }
        // SAFETY : la transaction ouverte ci-dessus, abandonnée.
        let _ = unsafe { wfp::FwpmTransactionAbort0(self.moteur) };
        pose
    }

    /// Bloque tout ce qui ne passe pas par la carte de LUID `carte`, sauf l'appli, la boucle locale, DHCP et la
    /// découverte des voisins.
    ///
    /// # Errors
    /// Les droits manquent, ou le pare-feu refuse une règle : aucune n'est alors posée.
    pub fn activer(carte: u64, sous_verrou: bool) -> Result<Self, String> {
        let coupe_circuit = Self::ouvrir()?;
        coupe_circuit.poser(carte, sous_verrou, true)?;
        Ok(coupe_circuit)
    }
}

impl Drop for CoupeCircuit {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY : la session ouverte par `ouvrir`, fermée une seule fois : Windows retire alors ses filtres.
        let _ = unsafe { wfp::FwpmEngineClose0(self.moteur) };
    }
}

#[cfg(test)]
mod essais {
    use std::net::IpAddr;
    use std::path::PathBuf;
    use std::time::Duration;

    use super::*;
    use crate::tunnel::{self, reseau, wgnt};

    fn dans_le_bac() {
        assert_eq!(
            std::env::var("USERNAME").as_deref(),
            Ok("WDAGUtilityAccount"),
            "cet essai ne tourne que dans Windows Sandbox"
        );
    }

    #[test]
    #[ignore = "demande les droits administrateur : à jouer dans Windows Sandbox"]
    fn les_regles_sont_acceptees_dans_une_transaction_annulee() {
        dans_le_bac();
        CoupeCircuit::ouvrir().unwrap().poser(1, false, false).unwrap();
    }

    /// Tente de sortir par la carte réseau elle-même, hors du tunnel, et note le résultat : jouée par le script du
    /// bac, avec puis sans les droits. Par le tunnel, tout le monde passe : c'est la sortie directe qui compte.
    #[test]
    #[ignore = "contacte 1.1.1.1 : à jouer dans Windows Sandbox"]
    fn sonde_reseau() {
        dans_le_bac();
        // Un dossier que le jeton sans droits lit et écrit aussi.
        let physique = std::fs::read_to_string(r"C:\Users\Public\physique.txt").unwrap();
        let depuis: std::net::SocketAddr = format!("{}:0", physique.trim()).parse().unwrap();
        let prise = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
        prise.bind(&depuis.into()).unwrap();
        let vers: std::net::SocketAddr = "1.1.1.1:443".parse().unwrap();
        let resultat = match prise.connect_timeout(&vers.into(), Duration::from_secs(6)) {
            Ok(()) => "ouvert".to_owned(),
            Err(e) => e.raw_os_error().unwrap_or(0).to_string(),
        };
        std::fs::write(r"C:\Users\Public\sonde.txt", resultat).unwrap();
    }

    /// Ouvre le tunnel vers un pair qui ne répond pas, pose le kill switch, signale qu'il est prêt, puis attend
    /// qu'on tue le processus : le script du bac fait ses essais pendant ce temps.
    #[test]
    #[ignore = "coupe le réseau : à jouer dans Windows Sandbox"]
    fn tient_le_kill_switch_jusqu_a_sa_mort() {
        dans_le_bac();
        let dll = PathBuf::from(std::env::var_os("ARIA_PILOTE").unwrap());
        let pret = PathBuf::from(std::env::var_os("ARIA_PRET").unwrap());
        let pilote = wgnt::Pilote::charger(&dll).unwrap();
        let carte = pilote
            .creer_carte(tunnel::NOM_CARTE, &tunnel::GUID_CARTE)
            .unwrap();
        carte
            .configurer(&wgnt::Configuration {
                cle_privee: [0x11; 32],
                port_ecoute: 51820,
                serveur: wgnt::Serveur {
                    cle_publique: [0x22; 32],
                    cle_partagee: None,
                    // Une adresse de documentation : personne ne répond, mais le pilote doit pouvoir lui écrire.
                    adresse: "203.0.113.1:51999".parse().unwrap(),
                    entretien: 1,
                },
            })
            .unwrap();
        let adresse = |a: &str| a.parse::<IpAddr>().unwrap();
        reseau::appliquer(
            carte.luid(),
            tunnel::GUID_CARTE,
            &reseau::Reglage {
                adresses: vec![(adresse("10.99.0.1"), 32)],
                dns: vec![adresse("127.0.0.1")],
            },
        )
        .unwrap();
        carte.monter(true).unwrap();
        let _coupe_circuit = CoupeCircuit::activer(carte.luid(), false).unwrap();
        std::fs::write(&pret, b"pret").unwrap();
        loop {
            let envoyes = carte.etat().unwrap().envoyes;
            std::fs::write(pret.with_extension("envoyes"), envoyes.to_string()).unwrap();
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}
