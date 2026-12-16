//! Le tube nommé du canal (décision 0018). Le processus élevé le crée, en premier exemplaire, fermé au réseau et
//! réservé au compte de l'utilisateur et au système ; chaque côté vérifie qui est en face avant d'échanger.
//!
//! Vérifier l'exe d'en face gêne un programme qui se ferait passer pour l'interface, sans l'empêcher : celui qui
//! s'injecte dans l'interface parle en son nom. Chaque opération reste donc sans danger quel que soit le demandeur.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use ::windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree};
use ::windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use ::windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_ATTRIBUTES, TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TOKEN_USER, TokenIntegrityLevel, TokenUser,
};
use ::windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use ::windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
    GetNamedPipeServerProcessId, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use ::windows::Win32::System::Threading::{
    OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use ::windows::core::{HSTRING, PWSTR};

use super::{Client, OperationPermanente, servir, sid_valide};

/// L'intégrité d'un processus qui a les droits administrateur.
pub const INTEGRITE_ELEVEE: u32 = 0x3000;

/// Le client n'ouvre jamais le tube en laissant le serveur agir en son nom.
const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;

/// Le tube d'une appli pour un compte.
pub fn nom_du_tube(appli: &str, sid: &str) -> String {
    format!(r"\\.\pipe\{appli}-eleve-{sid}")
}

/// Ce qu'on exige de l'autre côté du tube.
#[derive(Debug, Clone)]
pub struct Attendu {
    /// Le compte.
    pub sid: String,
    /// L'exe installé.
    pub exe: PathBuf,
    /// Zéro pour le client ; [`INTEGRITE_ELEVEE`] pour le serveur.
    pub integrite_minimale: u32,
}

/// Ce que Windows dit d'un processus.
#[derive(Debug, Clone)]
pub struct Processus {
    pub exe: PathBuf,
    pub sid: String,
    pub integrite: u32,
}

impl Processus {
    fn verifier(&self, attendu: &Attendu) -> io::Result<()> {
        let refus = |quoi: &str| Err(io::Error::new(io::ErrorKind::PermissionDenied, quoi.to_owned()));
        let exe = |chemin: &Path| chemin.to_string_lossy().to_lowercase();
        if self.sid != attendu.sid {
            return refus("l'autre côté du canal est un autre compte");
        }
        if exe(&self.exe) != exe(&attendu.exe) {
            return refus("l'autre côté du canal n'est pas l'exe installé");
        }
        if self.integrite < attendu.integrite_minimale {
            return refus("l'autre côté du canal n'a pas les droits attendus");
        }
        Ok(())
    }
}

/// Le côté élevé du tube. Il ne sert qu'un client à la fois.
#[derive(Debug)]
pub struct Serveur {
    tube: File,
}

impl Serveur {
    /// Crée le tube `nom` pour le compte `sid`.
    ///
    /// # Errors
    /// Le nom est déjà pris (un autre programme l'a créé avant), ou Windows refuse.
    #[allow(unsafe_code)]
    pub fn creer(nom: &str, sid: &str) -> io::Result<Self> {
        // Le SID entre dans la description des droits : rien d'autre qu'un SID ne doit s'y glisser.
        if !sid_valide(sid) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "compte illisible"));
        }
        let droits = HSTRING::from(format!("D:P(A;;GRGW;;;{sid})(A;;GA;;;SY)"));
        let mut description = PSECURITY_DESCRIPTOR::default();
        // SAFETY : la chaîne vit pendant l'appel ; Windows alloue la description, libérée plus bas.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &droits,
                SDDL_REVISION_1,
                &raw mut description,
                None,
            )
        }
        .map_err(io::Error::other)?;
        let attributs = SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
            lpSecurityDescriptor: description.0,
            bInheritHandle: false.into(),
        };
        // SAFETY : le nom et les attributs vivent pendant l'appel.
        let tube = unsafe {
            CreateNamedPipeW(
                &HSTRING::from(nom),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                0,
                0,
                0,
                Some(&raw const attributs),
            )
        };
        let creation = if tube.is_invalid() {
            Err(io::Error::last_os_error())
        } else {
            // SAFETY : le handle vient d'être créé et n'a pas d'autre propriétaire : le fichier le fermera.
            Ok(unsafe { File::from_raw_handle(tube.0) })
        };
        // SAFETY : le bloc vient de la conversion ci-dessus et n'est libéré qu'ici.
        unsafe { LocalFree(Some(HLOCAL(description.0))) };
        creation.map(|tube| Self { tube })
    }

    /// Attend un client et le vérifie avant de lire quoi que ce soit. Un client refusé est débranché.
    ///
    /// # Errors
    /// Le client n'est pas celui attendu, ou le tube ne se connecte pas.
    #[allow(unsafe_code)]
    pub fn attendre(&mut self, attendu: &Attendu) -> io::Result<Processus> {
        let tube = HANDLE(self.tube.as_raw_handle());
        // SAFETY : le handle du tube vit autant que `self`.
        if let Err(e) = unsafe { ConnectNamedPipe(tube, None) }
            && e.code() != ERROR_PIPE_CONNECTED.to_hresult()
        {
            self.debrancher();
            return Err(io::Error::other(e));
        }
        let mut pid = 0;
        // SAFETY : le handle du tube vit autant que `self` ; Windows écrit un entier.
        let client = unsafe { GetNamedPipeClientProcessId(tube, &raw mut pid) }
            .map_err(io::Error::other)
            .and_then(|()| decrire(pid))
            .and_then(|client| client.verifier(attendu).map(|()| client));
        if client.is_err() {
            self.debrancher();
        }
        client
    }

    /// Ferme la connexion en cours ; le tube attend alors un autre client.
    #[allow(unsafe_code)]
    pub fn debrancher(&mut self) {
        // SAFETY : le handle du tube vit autant que `self`. Sans client connecté, l'appel échoue sans effet.
        let _ = unsafe { DisconnectNamedPipe(HANDLE(self.tube.as_raw_handle())) };
    }
}

impl Read for Serveur {
    fn read(&mut self, tampon: &mut [u8]) -> io::Result<usize> {
        self.tube.read(tampon)
    }
}

impl Write for Serveur {
    fn write(&mut self, octets: &[u8]) -> io::Result<usize> {
        self.tube.write(octets)
    }

    fn flush(&mut self) -> io::Result<()> {
        // `FlushFileBuffers` attendrait que l'autre côté ait tout lu : rien à faire ici.
        Ok(())
    }
}

/// La vie du processus élevé : il attend son client, le sert jusqu'à ce qu'il ferme, puis rend la main. Il n'en sert
/// qu'un : une interface fermée ou plantée ne laisse aucun processus élevé derrière elle. Si personne ne passe le
/// contrôle avant `delai`, `personne` est appelé (le processus s'arrête).
///
/// # Errors
/// La connexion se coupe au milieu d'un message, ou le client envoie autre chose qu'une demande.
pub fn vivre(
    mut serveur: Serveur,
    attendu: &Attendu,
    operations: &[(&str, OperationPermanente)],
    delai: Duration,
    personne: impl FnOnce() + Send + 'static,
) -> io::Result<()> {
    let (arrive, attente) = channel::<()>();
    let veille = thread::spawn(move || {
        if attente.recv_timeout(delai) == Err(RecvTimeoutError::Timeout) {
            personne();
        }
    });
    let client = loop {
        match serveur.attendre(attendu) {
            Ok(client) => break client,
            // Un client refusé, ou parti avant d'être vérifié : le suivant.
            Err(_) => thread::sleep(Duration::from_millis(100)),
        }
    };
    drop(arrive);
    let _ = veille.join();
    servir(
        &mut serveur,
        operations,
        &Client { sid: client.sid },
        |_: &str| {},
    )
}

/// Côté interface : ouvre le tube `nom`, en attendant au plus `attente` qu'il existe, et vérifie le serveur avant
/// d'écrire quoi que ce soit.
///
/// # Errors
/// Le tube n'apparaît pas à temps, ou le serveur n'est pas celui attendu.
#[allow(unsafe_code)]
pub fn joindre(nom: &str, attendu: &Attendu, attente: Duration) -> io::Result<File> {
    let debut = Instant::now();
    let tube = loop {
        let ouverture = OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(nom);
        match ouverture {
            Ok(tube) => break tube,
            // Pas encore créé, ou occupé.
            Err(e) if debut.elapsed() < attente && matches!(e.raw_os_error(), Some(2 | 231)) => {
                thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(e),
        }
    };
    let mut pid = 0;
    // SAFETY : le handle vit autant que `tube` ; Windows écrit un entier.
    unsafe { GetNamedPipeServerProcessId(HANDLE(tube.as_raw_handle()), &raw mut pid) }
        .map_err(io::Error::other)?;
    decrire(pid)?.verifier(attendu)?;
    Ok(tube)
}

/// L'exe, le compte et l'intégrité du processus `pid`, ce qu'un processus sans droits peut aussi demander d'un
/// processus élevé du même compte.
///
/// # Errors
/// Le processus a disparu, ou Windows refuse.
#[allow(unsafe_code)]
pub fn decrire(pid: u32) -> io::Result<Processus> {
    // SAFETY : le handle ouvert est fermé plus bas, une seule fois.
    let processus =
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.map_err(io::Error::other)?;
    let mut jeton = HANDLE::default();
    let mut chemin = [0u16; 1024];
    let mut longueur = 1024;
    // SAFETY : Windows écrit au plus la taille donnée, dans un tampon qui vit pendant l'appel.
    let exe = unsafe {
        QueryFullProcessImageNameW(
            processus,
            PROCESS_NAME_WIN32,
            PWSTR(chemin.as_mut_ptr()),
            &raw mut longueur,
        )
    };
    // SAFETY : le handle du processus est ouvert ; le jeton ouvert est fermé plus bas.
    let ouverture = unsafe { OpenProcessToken(processus, TOKEN_QUERY, &raw mut jeton) };
    let lu = exe.and(ouverture).map_err(io::Error::other).and_then(|()| {
        let exe = chemin
            .get(..longueur as usize)
            .map(|c| PathBuf::from(String::from_utf16_lossy(c)))
            .ok_or_else(|| io::Error::other("chemin illisible"))?;
        Ok(Processus {
            exe,
            sid: compte(jeton)?,
            integrite: integrite(jeton)?,
        })
    });
    if !jeton.is_invalid() {
        // SAFETY : le jeton ouvert ci-dessus, fermé une seule fois.
        let _ = unsafe { CloseHandle(jeton) };
    }
    // SAFETY : le processus ouvert ci-dessus, fermé une seule fois.
    let _ = unsafe { CloseHandle(processus) };
    lu
}

#[allow(unsafe_code)]
fn compte(jeton: HANDLE) -> io::Result<String> {
    // Assez grand et aligné pour un `TOKEN_USER` et son SID.
    let mut tampon = [0u64; 32];
    let mut longueur = 0;
    // SAFETY : Windows écrit au plus la taille donnée, dans un tampon qui vit pendant l'appel.
    unsafe {
        GetTokenInformation(
            jeton,
            TokenUser,
            Some(tampon.as_mut_ptr().cast()),
            u32::try_from(size_of_val(&tampon)).unwrap_or(0),
            &raw mut longueur,
        )
    }
    .map_err(io::Error::other)?;
    // SAFETY : l'appel a réussi : le tampon commence par un `TOKEN_USER`, dont le SID pointe dans ce tampon.
    texte_du_sid(unsafe { (*tampon.as_ptr().cast::<TOKEN_USER>()).User.Sid })
}

#[allow(unsafe_code)]
fn texte_du_sid(sid: PSID) -> io::Result<String> {
    let mut texte = PWSTR::null();
    // SAFETY : le SID vient d'un tampon vivant de l'appelant ; Windows alloue la chaîne, libérée après sa copie.
    unsafe { ConvertSidToStringSidW(sid, &raw mut texte) }.map_err(io::Error::other)?;
    // SAFETY : Windows vient d'écrire une chaîne UTF-16 terminée par un zéro.
    let copie = unsafe { texte.to_string() }.map_err(io::Error::other);
    // SAFETY : le bloc vient de ConvertSidToStringSidW et n'est libéré qu'ici.
    unsafe { LocalFree(Some(HLOCAL(texte.0.cast()))) };
    copie
}

#[allow(unsafe_code)]
fn integrite(jeton: HANDLE) -> io::Result<u32> {
    let mut tampon = [0u64; 32];
    let mut longueur = 0;
    // SAFETY : Windows écrit au plus la taille donnée, dans un tampon qui vit pendant l'appel.
    unsafe {
        GetTokenInformation(
            jeton,
            TokenIntegrityLevel,
            Some(tampon.as_mut_ptr().cast()),
            u32::try_from(size_of_val(&tampon)).unwrap_or(0),
            &raw mut longueur,
        )
    }
    .map_err(io::Error::other)?;
    // SAFETY : l'appel a réussi : le tampon commence par un `TOKEN_MANDATORY_LABEL`, dont le SID pointe dedans.
    let sid = unsafe { (*tampon.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid };
    // SAFETY : un SID d'intégrité valide a au moins une sous-autorité ; la dernière est son niveau.
    unsafe {
        let nombre = *GetSidSubAuthorityCount(sid);
        Ok(*GetSidSubAuthority(sid, u32::from(nombre.saturating_sub(1))))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::canal::demander;

    fn ping(_: &Client, _: &Value) -> Result<Value, String> {
        Ok(json!("pong"))
    }

    const LISTE: &[(&str, OperationPermanente)] = &[("ping", ping)];

    fn moi() -> Processus {
        decrire(std::process::id()).unwrap()
    }

    /// Ce processus de test, des deux côtés du tube.
    fn attendu() -> Attendu {
        let moi = moi();
        Attendu {
            sid: moi.sid,
            exe: moi.exe,
            integrite_minimale: 0,
        }
    }

    fn tube(essai: &str) -> String {
        nom_du_tube(&format!("Aria-Test-{}-{essai}", std::process::id()), &moi().sid)
    }

    const ATTENTE: Duration = Duration::from_secs(10);

    #[test]
    fn le_ping_passe_entre_deux_cotes_verifies() {
        let nom = tube("ping");
        let mut serveur = Serveur::creer(&nom, &moi().sid).unwrap();
        let service = thread::spawn(move || {
            let client = serveur.attendre(&attendu()).unwrap();
            servir(&mut serveur, LISTE, &Client { sid: client.sid }, |_| {}).unwrap();
        });
        let mut flux = joindre(&nom, &attendu(), ATTENTE).unwrap();
        assert_eq!(
            demander(&mut flux, 1, "ping", Value::Null).unwrap(),
            Ok(json!("pong"))
        );
        assert!(
            demander(&mut flux, 2, "format-disque", Value::Null)
                .unwrap()
                .is_err()
        );
        drop(flux);
        service.join().unwrap();
    }

    #[test]
    fn un_client_qui_n_est_pas_l_exe_attendu_est_debranche() {
        let nom = tube("client");
        let mut serveur = Serveur::creer(&nom, &moi().sid).unwrap();
        let service = thread::spawn(move || {
            let autre = Attendu {
                exe: PathBuf::from(r"C:\autre.exe"),
                ..attendu()
            };
            assert_eq!(
                serveur.attendre(&autre).unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
        });
        let mut flux = joindre(&nom, &attendu(), ATTENTE).unwrap();
        service.join().unwrap();
        assert!(demander(&mut flux, 1, "ping", Value::Null).is_err());
    }

    #[test]
    fn un_serveur_d_un_autre_exe_ou_sans_les_droits_est_refuse() {
        let nom = tube("serveur");
        let _serveur = Serveur::creer(&nom, &moi().sid).unwrap();
        let autre = Attendu {
            exe: PathBuf::from(r"C:\autre.exe"),
            ..attendu()
        };
        assert_eq!(
            joindre(&nom, &autre, ATTENTE).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn un_serveur_sous_le_niveau_demande_est_refuse() {
        let nom = tube("niveau");
        let _serveur = Serveur::creer(&nom, &moi().sid).unwrap();
        let plus_haut = Attendu {
            integrite_minimale: moi().integrite + 1,
            ..attendu()
        };
        assert_eq!(
            joindre(&nom, &plus_haut, ATTENTE).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn le_processus_s_arrete_quand_son_client_ferme() {
        let nom = tube("vie");
        let serveur = Serveur::creer(&nom, &moi().sid).unwrap();
        let service =
            thread::spawn(move || vivre(serveur, &attendu(), LISTE, ATTENTE, || panic!("personne")));
        let mut flux = joindre(&nom, &attendu(), ATTENTE).unwrap();
        assert_eq!(
            demander(&mut flux, 1, "ping", Value::Null).unwrap(),
            Ok(json!("pong"))
        );
        drop(flux);
        service.join().unwrap().unwrap();
    }

    #[test]
    fn sans_client_le_delai_est_signale() {
        let nom = tube("seul");
        let serveur = Serveur::creer(&nom, &moi().sid).unwrap();
        let (dit, entendu) = channel();
        let pour_debloquer = nom.clone();
        let service = thread::spawn(move || {
            vivre(
                serveur,
                &attendu(),
                LISTE,
                Duration::from_millis(200),
                move || {
                    dit.send(()).unwrap();
                    // Dans l'appli, le processus s'arrête ici ; le test débloque l'attente en se connectant.
                    drop(joindre(&pour_debloquer, &attendu(), ATTENTE).unwrap());
                },
            )
        });
        entendu.recv_timeout(ATTENTE).unwrap();
        service.join().unwrap().unwrap();
    }

    #[test]
    fn un_tube_deja_pris_ne_se_cree_pas_une_seconde_fois() {
        let nom = tube("double");
        let _premier = Serveur::creer(&nom, &moi().sid).unwrap();
        assert!(Serveur::creer(&nom, &moi().sid).is_err());
    }

    #[test]
    fn un_compte_qui_n_est_pas_un_sid_est_refuse() {
        assert!(Serveur::creer(&tube("sid"), "S-1-5-18)(A;;GA;;;WD").is_err());
    }
}
