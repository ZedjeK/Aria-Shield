//! Le verrou au démarrage : les règles du kill switch sans le tunnel, **persistantes**, posées dès le démarrage de
//! Windows. Elles survivent au redémarrage et aux plantages : seules la désactivation de la protection, « Quitter »
//! et `--deverrouiller` les retirent. Les identifiants sont ceux de la 0.12, pour retirer aussi son verrou.

use windows::Win32::NetworkManagement::WindowsFilteringPlatform as wfp;
use windows::Win32::System::Rpc::RPC_C_AUTHN_WINNT;
use windows::Win32::System::Threading::INFINITE;
use windows::core::{GUID, PCWSTR};

use super::{Identite, large, libelle, poser_filtre, regles};

const FOURNISSEUR: GUID = GUID::from_values(
    0xf77d_c011,
    0x7581,
    0x4d38,
    [0xbd, 0xe6, 0xcc, 0xe4, 0x78, 0xbb, 0x9d, 0xfb],
);
const SOUS_COUCHE: GUID = GUID::from_values(
    0xfef1_4eb2,
    0x878e,
    0x456c,
    [0xa1, 0x2e, 0x9f, 0xf7, 0x1d, 0x12, 0x54, 0xc5],
);
/// La 0.12 numérotait ses filtres en changeant le dernier octet de cette clé, 64 au plus.
const FILTRES_MAX: u8 = 64;
const INTROUVABLES: [u32; 3] = [0x8032_0003, 0x8032_0005, 0x8032_0007];

fn cle_de_filtre(rang: u8) -> GUID {
    GUID::from_values(
        0xdbc2_72ca,
        0xe113,
        0x4671,
        [0xbd, 0x73, 0xbb, 0xa4, 0xaf, 0x07, 0xc3, rang],
    )
}

/// Les règles persistantes : celles du kill switch, sans carte de tunnel.
fn du_verrou() -> Vec<regles::Regle> {
    regles::regles(0, false)
        .into_iter()
        .filter(|r| r.nom != "Tunnel")
        .collect()
}

/// Une session ordinaire : ce qu'elle pose reste après sa fermeture.
struct Session(windows::Win32::Foundation::HANDLE);

impl Session {
    #[allow(unsafe_code)]
    fn ouvrir() -> Result<Self, String> {
        let session = wfp::FWPM_SESSION0 {
            txnWaitTimeoutInMSec: INFINITE,
            ..Default::default()
        };
        let mut moteur = windows::Win32::Foundation::HANDLE::default();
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
        super::verifier(code, "l'ouverture du pare-feu (droits administrateur ?)")?;
        Ok(Self(moteur))
    }

    /// Joue `geste` dans une transaction : tout, ou rien.
    #[allow(unsafe_code)]
    fn transaction(&self, geste: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        // SAFETY : la session est ouverte.
        super::verifier(unsafe { wfp::FwpmTransactionBegin0(self.0, 0) }, "la transaction")?;
        let fait = geste();
        if fait.is_ok() {
            // SAFETY : la transaction ouverte ci-dessus.
            return super::verifier(unsafe { wfp::FwpmTransactionCommit0(self.0) }, "la validation");
        }
        // SAFETY : la transaction ouverte ci-dessus, abandonnée.
        let _ = unsafe { wfp::FwpmTransactionAbort0(self.0) };
        fait
    }
}

impl Drop for Session {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY : la session ouverte par `ouvrir`, fermée une seule fois.
        let _ = unsafe { wfp::FwpmEngineClose0(self.0) };
    }
}

/// Un retrait d'un objet déjà absent n'est pas une erreur.
fn retrait(code: u32, quoi: &str) -> Result<(), String> {
    if INTROUVABLES.contains(&code) {
        return Ok(());
    }
    super::verifier(code, quoi)
}

#[allow(unsafe_code)]
fn retirer_dans(session: &Session) -> Result<(), String> {
    for rang in 0..FILTRES_MAX {
        let cle = cle_de_filtre(rang);
        // SAFETY : session ouverte, clé locale.
        retrait(
            unsafe { wfp::FwpmFilterDeleteByKey0(session.0, &raw const cle) },
            "le retrait d'un filtre",
        )?;
    }
    let (sous_couche, fournisseur) = (SOUS_COUCHE, FOURNISSEUR);
    // SAFETY : session ouverte, clés constantes.
    retrait(
        unsafe { wfp::FwpmSubLayerDeleteByKey0(session.0, &raw const sous_couche) },
        "le retrait de la sous-couche",
    )?;
    // SAFETY : idem.
    retrait(
        unsafe { wfp::FwpmProviderDeleteByKey0(session.0, &raw const fournisseur) },
        "le retrait du fournisseur",
    )
}

#[allow(unsafe_code)]
fn poser_dans(session: &Session, identite: &Identite) -> Result<(), String> {
    let mut nom = large("Aria Shield : verrou au démarrage");
    let fournisseur = wfp::FWPM_PROVIDER0 {
        providerKey: FOURNISSEUR,
        displayData: libelle(&mut nom),
        flags: wfp::FWPM_PROVIDER_FLAG_PERSISTENT,
        ..Default::default()
    };
    // SAFETY : la structure et son nom vivent pendant l'appel.
    super::verifier(
        unsafe { wfp::FwpmProviderAdd0(session.0, &raw const fournisseur, None) },
        "le fournisseur du verrou",
    )?;
    let mut cle = FOURNISSEUR;
    let sous_couche = wfp::FWPM_SUBLAYER0 {
        subLayerKey: SOUS_COUCHE,
        displayData: libelle(&mut nom),
        flags: wfp::FWPM_SUBLAYER_FLAG_PERSISTENT,
        providerKey: &raw mut cle,
        // Juste sous la sous-couche du kill switch, dont le tunnel « en dur » passe outre.
        weight: u16::MAX - 1,
        ..Default::default()
    };
    // SAFETY : la structure, son nom et la clé du fournisseur vivent pendant l'appel.
    super::verifier(
        unsafe { wfp::FwpmSubLayerAdd0(session.0, &raw const sous_couche, None) },
        "la sous-couche du verrou",
    )?;
    for (rang, regle) in (0..FILTRES_MAX).zip(du_verrou()) {
        poser_filtre(
            session.0,
            FOURNISSEUR,
            SOUS_COUCHE,
            &regle,
            identite,
            Some(cle_de_filtre(rang)),
        )?;
    }
    Ok(())
}

/// Pose le verrou, à la place de tout verrou déjà là.
///
/// # Errors
/// Les droits manquent, ou le pare-feu refuse une règle : rien ne change alors.
pub fn poser() -> Result<(), String> {
    let identite = Identite::courante()?;
    let session = Session::ouvrir()?;
    session.transaction(|| {
        retirer_dans(&session)?;
        poser_dans(&session, &identite)
    })
}

/// Retire le verrou, celui de la 0.12 compris. Sans verrou, ne fait rien.
///
/// # Errors
/// Les droits manquent, ou le pare-feu refuse.
pub fn retirer() -> Result<(), String> {
    let session = Session::ouvrir()?;
    session.transaction(|| retirer_dans(&session))
}

/// Un verrou est-il posé ?
///
/// # Errors
/// Le pare-feu ne répond pas.
#[allow(unsafe_code)]
pub fn pose() -> Result<bool, String> {
    let session = Session::ouvrir()?;
    let mut fournisseur: *mut wfp::FWPM_PROVIDER0 = std::ptr::null_mut();
    let cle = FOURNISSEUR;
    // SAFETY : session ouverte ; le bloc rendu est libéré ci-dessous.
    let code = unsafe { wfp::FwpmProviderGetByKey0(session.0, &raw const cle, &raw mut fournisseur) };
    if INTROUVABLES.contains(&code) {
        return Ok(false);
    }
    super::verifier(code, "la lecture du verrou")?;
    // SAFETY : alloué par Windows, libéré une seule fois.
    unsafe { wfp::FwpmFreeMemory0((&raw mut fournisseur).cast()) };
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_verrou_bloque_tout_sauf_le_reseau_local_et_l_appli() {
        let r = du_verrou();
        assert!(r.iter().all(|x| x.nom != "Tunnel"));
        assert_eq!(r.iter().filter(|x| !x.permet).count(), 4);
        assert!(r.len() < usize::from(FILTRES_MAX));
    }

    #[test]
    fn les_cles_des_filtres_sont_celles_de_la_012() {
        assert_eq!(
            cle_de_filtre(0),
            GUID::from_u128(0xdbc272ca_e113_4671_bd73_bba4af07c300)
        );
        assert_eq!(cle_de_filtre(63).data4[7], 63);
    }

    #[test]
    #[ignore = "coupe le réseau : à jouer dans Windows Sandbox"]
    fn le_verrou_se_pose_se_voit_et_se_retire() {
        assert_eq!(std::env::var("USERNAME").as_deref(), Ok("WDAGUtilityAccount"));
        retirer().unwrap();
        assert!(!pose().unwrap());
        poser().unwrap();
        assert!(pose().unwrap());
        // Une seconde pose remplace la première sans erreur.
        poser().unwrap();
        let dehors = std::net::TcpStream::connect_timeout(
            &"1.1.1.1:443".parse().unwrap(),
            std::time::Duration::from_secs(3),
        );
        retirer().unwrap();
        assert!(!pose().unwrap());
        // Sans réseau dans le bac, la connexion échoue de toute façon ; avec réseau, le verrou l'a bloquée.
        assert!(dehors.is_err() || std::env::var_os("ARIA_AVEC_RESEAU").is_none());
    }

    /// Laisse le verrou en place : le script du bac l'attaque, puis le retire par `--deverrouiller`.
    #[test]
    #[ignore = "coupe le réseau : à jouer dans Windows Sandbox"]
    fn pose_le_verrou_et_le_laisse() {
        assert_eq!(std::env::var("USERNAME").as_deref(), Ok("WDAGUtilityAccount"));
        poser().unwrap();
        assert!(pose().unwrap());
    }
}
