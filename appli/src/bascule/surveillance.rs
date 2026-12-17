//! Être prévenu quand les cartes réseau changent, au lieu de les relire en boucle (décision 0015). Un changement en
//! entraîne souvent plusieurs : on attend que le calme revienne avant d'agir.

use std::ffi::c_void;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use ::windows::Win32::Foundation::HANDLE;
use ::windows::Win32::NetworkManagement::IpHelper::{
    CancelMibChangeNotify2, MIB_IPINTERFACE_ROW, MIB_NOTIFICATION_TYPE, NotifyIpInterfaceChange,
};
use ::windows::Win32::Networking::WinSock::AF_UNSPEC;

/// Le calme attendu après le dernier changement.
const CALME: Duration = Duration::from_secs(2);

#[allow(unsafe_code)]
unsafe extern "system" fn prevenir(
    contexte: *const c_void,
    _ligne: *const MIB_IPINTERFACE_ROW,
    _genre: MIB_NOTIFICATION_TYPE,
) {
    // SAFETY : le contexte est l'émetteur boîté par `Surveillance`, qui annule l'abonnement avant de le libérer.
    if let Some(emetteur) = unsafe { contexte.cast::<Sender<()>>().as_ref() } {
        let _ = emetteur.send(());
    }
}

/// L'abonnement aux changements de cartes ; le laisser tomber l'annule et arrête son fil.
pub struct Surveillance {
    poignee: HANDLE,
    emetteur: *mut Sender<()>,
}

// SAFETY : la poignée et l'émetteur boîté appartiennent au processus ; une seule valeur les tient.
#[allow(unsafe_code)]
unsafe impl Send for Surveillance {}

/// Appelle `agir` après chaque salve de changements, jusqu'à la fin de l'abonnement.
fn suivre(recepteur: &Receiver<()>, agir: impl Fn()) {
    while recepteur.recv().is_ok() {
        while recepteur.recv_timeout(CALME).is_ok() {}
        agir();
    }
}

impl Surveillance {
    /// S'abonne ; `agir` est appelée sur un fil à part.
    ///
    /// # Errors
    /// Windows refuse l'abonnement.
    #[allow(unsafe_code)]
    pub fn demarrer(agir: impl Fn() + Send + 'static) -> Result<Self, String> {
        let (emetteur, recepteur) = channel();
        let emetteur = Box::into_raw(Box::new(emetteur));
        let mut poignee = HANDLE::default();
        // SAFETY : la fonction a la signature attendue ; le contexte vit jusqu'à l'annulation.
        let code = unsafe {
            NotifyIpInterfaceChange(
                AF_UNSPEC,
                Some(prevenir),
                Some(emetteur.cast_const().cast()),
                false,
                &raw mut poignee,
            )
        };
        if let Err(e) = code.ok() {
            // SAFETY : l'abonnement a échoué : personne d'autre ne tient la boîte.
            drop(unsafe { Box::from_raw(emetteur) });
            return Err(format!("Windows ne prévient pas des changements de cartes : {e}"));
        }
        std::thread::spawn(move || suivre(&recepteur, agir));
        Ok(Self { poignee, emetteur })
    }
}

impl Drop for Surveillance {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY : la poignée de l'abonnement ; au retour, aucun appel de `prevenir` n'est en cours.
        let _ = unsafe { CancelMibChangeNotify2(self.poignee) };
        // SAFETY : plus personne ne lit la boîte ; la libérer ferme le canal, et le fil s'arrête.
        drop(unsafe { Box::from_raw(self.emetteur) });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn une_salve_de_changements_ne_fait_agir_qu_une_fois() {
        let (emetteur, recepteur) = channel();
        let fois = Arc::new(AtomicUsize::new(0));
        let compte = Arc::clone(&fois);
        let fil = std::thread::spawn(move || {
            suivre(&recepteur, || {
                compte.fetch_add(1, Ordering::SeqCst);
            });
        });
        for _ in 0..5 {
            emetteur.send(()).unwrap();
        }
        drop(emetteur);
        fil.join().unwrap();
        assert_eq!(fois.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn l_abonnement_se_pose_et_se_retire() {
        drop(Surveillance::demarrer(|| {}).unwrap());
    }
}
