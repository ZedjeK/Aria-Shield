//! Le résolveur local : Unbound, livré à côté de l'exe, lancé par le processus élevé sur la boucle locale seulement.
//! Il interroge lui-même les serveurs racine puis ceux de chaque domaine, sans passer par un DNS tiers. Son empreinte
//! est vérifiée avant chaque lancement, il meurt avec le processus élevé, et il est relancé trois fois au plus en dix
//! minutes.

pub mod dossier;
pub mod sonde;

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, UdpSocket};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows::core::PCWSTR;

/// L'empreinte SHA-256 d'`unbound.exe` 1.26.1, la même que celle de la 0.12.
pub const EMPREINTE: &str = "8fd7f2d2ad66261ea09e345dd0ffcde7428c404f474fcf459ef6c3d05470fa24";
/// L'ancre DNSSEC racine publiée par l'IANA ; Unbound la tient ensuite à jour lui-même (RFC 5011).
const CLE_RACINE: &str = include_str!("../../unbound/root.key");
const GABARIT: &str = include_str!("../../unbound/unbound.conf.tmpl");
/// Le domaine réservé qui doit toujours se résoudre.
const DOMAINE_TEMOIN: &str = "example.com";
/// Un domaine volontairement signé de travers : un résolveur qui valide doit le refuser.
const DOMAINE_CASSE: &str = "dnssec-failed.org";
const ATTENTE_DEMARRAGE: Duration = Duration::from_secs(12);
const ATTENTE_REPONSE: Duration = Duration::from_secs(3);
const RELANCES_MAX: usize = 3;
const FENETRE_RELANCES: Duration = Duration::from_secs(600);

const BOUCLE: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 53);

/// La configuration d'Unbound pour `dossier`. Avec `ipv6`, il écoute aussi sur `::1`, sinon Windows passerait par
/// l'IPv6 de la box. `inclus` est le fichier de blocage, s'il y en a un.
#[must_use]
pub fn configuration(dossier: &Path, ipv6: bool, inclus: Option<&Path>) -> String {
    let barres = |chemin: &Path| chemin.display().to_string().replace('\\', "/");
    let v6 = if ipv6 {
        "    interface: ::1\n    access-control: ::1 allow\n    do-ip6: yes\n    prefer-ip4: yes\n"
    } else {
        "    do-ip6: no\n"
    };
    // Le gabarit peut avoir pris des fins de ligne Windows au clonage : le repère ne serait plus trouvé.
    let mut texte = GABARIT
        .replace("\r\n", "\n")
        .replace("{{IPV6}}\n", v6)
        .replace("{{DIR}}", &barres(dossier));
    if let Some(inclus) = inclus {
        texte.push_str("\n# Blocage des pubs et des traceurs (fichier généré par Aria)\n");
        texte.push_str(&format!("include: \"{}\"\n", barres(inclus)));
    }
    texte
}

/// `::1` est-il utilisable sur ce PC ?
#[must_use]
pub fn ipv6_disponible() -> bool {
    UdpSocket::bind((Ipv6Addr::LOCALHOST, 0)).is_ok()
}

/// Personne ne doit déjà écouter le port 53 de la boucle locale.
fn port_libre(ipv6: bool) -> Result<(), String> {
    let mut adresses = vec![BOUCLE];
    if ipv6 {
        adresses.push(SocketAddr::new(Ipv6Addr::LOCALHOST.into(), 53));
    }
    for adresse in adresses {
        UdpSocket::bind(adresse)
            .map(drop)
            .and_then(|()| TcpListener::bind(adresse).map(drop))
            .map_err(|_| {
                "le port 53 est déjà pris : un autre service DNS tourne sur ce PC. Arrête-le, puis réessaie."
                    .to_owned()
            })?;
    }
    Ok(())
}

/// `unbound.exe`, à côté de l'exe de l'appli, tenu ouvert en lecture seule après contrôle de son empreinte.
fn moteur_verifie(chemin: &Path) -> Result<File, String> {
    /// `FILE_SHARE_READ` : d'autres lisent, personne n'écrit ni ne remplace le fichier contrôlé.
    const LECTURE_SEULE: u32 = 1;
    let mut fichier = OpenOptions::new()
        .read(true)
        .share_mode(LECTURE_SEULE)
        .open(chemin)
        .map_err(|e| format!("unbound.exe ne s'ouvre pas : réinstalle l'appli ({e})"))?;
    let mut calcul = Sha256::new();
    let mut tampon = vec![0_u8; 64 * 1024];
    loop {
        let lus = fichier
            .read(&mut tampon)
            .map_err(|e| format!("unbound.exe ne se lit pas : {e}"))?;
        match tampon.get(..lus) {
            Some(morceau) if !morceau.is_empty() => calcul.update(morceau),
            _ => break,
        }
    }
    let lue: String = calcul.finalize().iter().map(|o| format!("{o:02x}")).collect();
    if lue != EMPREINTE {
        return Err("unbound.exe n'a pas l'empreinte attendue : réinstalle l'appli".to_owned());
    }
    Ok(fichier)
}

fn chemin_du_moteur() -> Result<PathBuf, String> {
    #[cfg(test)]
    if let Some(chemin) = std::env::var_os("ARIA_UNBOUND") {
        return Ok(PathBuf::from(chemin));
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("unbound.exe")))
        .ok_or_else(|| "dossier de l'appli introuvable".to_owned())
}

/// Le groupe de processus qui tue ses membres quand le processus élevé disparaît, plantage compris.
#[allow(unsafe_code)]
fn groupe() -> Result<HANDLE, String> {
    /// La poignée reste ouverte jusqu'à la fin du processus : c'est sa fermeture qui tue Unbound.
    static GROUPE: OnceLock<usize> = OnceLock::new();
    if let Some(&poignee) = GROUPE.get() {
        return Ok(HANDLE(poignee as *mut _));
    }
    // SAFETY : un groupe anonyme, sans attributs.
    let poignee = unsafe { CreateJobObjectW(None, PCWSTR::null()) }
        .map_err(|e| format!("le groupe du résolveur ne se crée pas : {e}"))?;
    let mut limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limites.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let taille = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).unwrap_or(0);
    // SAFETY : la structure annoncée est passée avec sa taille et vit pendant l'appel.
    unsafe {
        SetInformationJobObject(
            poignee,
            JobObjectExtendedLimitInformation,
            (&raw const limites).cast(),
            taille,
        )
    }
    .map_err(|e| format!("le groupe du résolveur ne se règle pas : {e}"))?;
    Ok(HANDLE(*GROUPE.get_or_init(|| poignee.0 as usize) as *mut _))
}

/// Ce que les deux tests du résolveur ont donné.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Essai {
    pub resolution: bool,
    pub dnssec: bool,
    pub detail: String,
}

/// Résout le témoin, puis vérifie que le domaine mal signé est refusé.
#[must_use]
pub fn essayer() -> Essai {
    let mut essai = Essai::default();
    match sonde::interroger(BOUCLE, DOMAINE_TEMOIN, ATTENTE_REPONSE) {
        Ok(r) if r.code == sonde::SANS_ERREUR && r.enregistrements > 0 => essai.resolution = true,
        Ok(r) => {
            essai.detail = format!("{DOMAINE_TEMOIN} ne se résout pas (code {})", r.code);
            return essai;
        }
        Err(e) => {
            essai.detail = e;
            return essai;
        }
    }
    match sonde::interroger(BOUCLE, DOMAINE_CASSE, ATTENTE_REPONSE * 2) {
        Ok(r) if r.code == sonde::ECHEC_SERVEUR => {
            essai.dnssec = true;
            essai.detail = "résolution réussie, signature DNSSEC invalide bien rejetée".to_owned();
        }
        Ok(_) => {
            essai.detail = format!("{DOMAINE_CASSE} a été résolu : DNSSEC n'est pas vérifié");
        }
        Err(e) => essai.detail = format!("test DNSSEC impossible : {e}"),
    }
    essai
}

/// Unbound en marche, et ce qu'il faut pour le relancer.
pub struct Moteur {
    enfant: Child,
    dossier: PathBuf,
    inclus: Option<PathBuf>,
    pub ipv6: bool,
    relances: Vec<Instant>,
}

impl Moteur {
    fn lancer_processus(dossier: &Path, ipv6: bool, inclus: Option<&Path>) -> Result<Child, String> {
        let chemin = chemin_du_moteur()?;
        let controle = moteur_verifie(&chemin)?;
        let cle = dossier.join("root.key");
        // Unbound tient cette clé à jour lui-même : elle n'est écrite que si elle manque.
        if !cle.is_file() {
            fs::write(&cle, CLE_RACINE).map_err(|e| format!("clé racine non écrite : {e}"))?;
        }
        let config = dossier.join("unbound.conf");
        fs::write(&config, configuration(dossier, ipv6, inclus))
            .map_err(|e| format!("configuration non écrite : {e}"))?;
        port_libre(ipv6)?;
        // Un journal neuf à chaque lancement : le compteur du blocage repart de zéro avec lui.
        let _ = fs::remove_file(dossier.join("unbound.log"));
        let console = File::create(dossier.join("unbound-console.log"))
            .map_err(|e| format!("journal d'Unbound non créé : {e}"))?;
        let erreurs = console
            .try_clone()
            .map_err(|e| format!("journal d'Unbound non créé : {e}"))?;
        let groupe = groupe()?;
        // Sans l'environnement du compte : l'OpenSSL d'Unbound lit OPENSSL_CONF, qui peut charger une DLL.
        let mut enfant = crate::systeme::commande(&chemin)
            .arg("-d")
            .arg("-c")
            .arg(&config)
            .current_dir(dossier)
            .stdin(Stdio::null())
            .stdout(console)
            .stderr(erreurs)
            .spawn()
            .map_err(|e| format!("Unbound ne se lance pas : {e}"))?;
        drop(controle);
        #[allow(unsafe_code)]
        // SAFETY : la poignée de l'enfant qui vient de naître, et le groupe tenu pour la vie du processus.
        let lie = unsafe { AssignProcessToJobObject(groupe, HANDLE(enfant.as_raw_handle())) };
        if let Err(e) = lie {
            let _ = enfant.kill();
            let _ = enfant.wait();
            return Err(format!("Unbound n'a pas pu être rattaché à l'appli : {e}"));
        }
        Ok(enfant)
    }

    /// La dernière ligne utile des journaux, pour dire pourquoi un lancement a raté.
    fn derniere_ligne(dossier: &Path) -> String {
        ["unbound.log", "unbound-console.log"]
            .iter()
            .filter_map(|nom| {
                let mut fichier = File::open(dossier.join(nom)).ok()?;
                let longueur = fichier.metadata().ok()?.len();
                fichier
                    .seek(SeekFrom::Start(longueur.saturating_sub(4096)))
                    .ok()?;
                let mut fin = Vec::new();
                fichier.read_to_end(&mut fin).ok()?;
                String::from_utf8_lossy(&fin)
                    .lines()
                    .rev()
                    .map(str::trim)
                    .find(|l| !l.is_empty())
                    .map(str::to_owned)
            })
            .next()
            .unwrap_or_else(|| "aucun détail".to_owned())
    }

    fn attendre_reponse(enfant: &mut Child, dossier: &Path) -> Result<(), String> {
        let limite = Instant::now() + ATTENTE_DEMARRAGE;
        while Instant::now() < limite {
            if !matches!(enfant.try_wait(), Ok(None)) {
                return Err(format!(
                    "Unbound s'est arrêté au démarrage : {}",
                    Self::derniere_ligne(dossier)
                ));
            }
            if sonde::interroger(BOUCLE, DOMAINE_TEMOIN, ATTENTE_REPONSE).is_ok() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(400));
        }
        let _ = enfant.kill();
        let _ = enfant.wait();
        Err("Unbound ne répond pas : vérifie ta connexion Internet".to_owned())
    }

    /// Lance Unbound et attend sa première réponse.
    ///
    /// # Errors
    /// Le moteur manque ou n'est pas le bon, le port 53 est pris, ou Unbound ne répond pas.
    pub fn demarrer(inclus: Option<PathBuf>) -> Result<Self, String> {
        let dossier = dossier::preparer()?;
        let ipv6 = ipv6_disponible();
        let mut enfant = Self::lancer_processus(&dossier, ipv6, inclus.as_deref())?;
        Self::attendre_reponse(&mut enfant, &dossier)?;
        Ok(Self {
            enfant,
            dossier,
            inclus,
            ipv6,
            relances: Vec::new(),
        })
    }

    /// Relance Unbound avec un autre fichier de blocage (ou sans).
    ///
    /// # Errors
    /// Il ne redémarre pas : le résolveur est alors arrêté.
    pub fn recharger(&mut self, inclus: Option<PathBuf>) -> Result<(), String> {
        self.tuer();
        self.enfant = Self::lancer_processus(&self.dossier, self.ipv6, inclus.as_deref())?;
        self.inclus = inclus;
        Self::attendre_reponse(&mut self.enfant, &self.dossier)
    }

    /// Relance un Unbound tombé tout seul. Rend faux quand il n'y a rien à faire.
    ///
    /// # Errors
    /// Il est tombé trop souvent, ou ne redémarre pas.
    pub fn surveiller(&mut self) -> Result<bool, String> {
        if matches!(self.enfant.try_wait(), Ok(None)) {
            return Ok(false);
        }
        self.relances.retain(|quand| quand.elapsed() < FENETRE_RELANCES);
        if self.relances.len() >= RELANCES_MAX {
            return Err("le résolveur est tombé trois fois en dix minutes".to_owned());
        }
        self.relances.push(Instant::now());
        self.enfant = Self::lancer_processus(&self.dossier, self.ipv6, self.inclus.as_deref())?;
        Self::attendre_reponse(&mut self.enfant, &self.dossier)?;
        Ok(true)
    }

    fn tuer(&mut self) {
        let _ = self.enfant.kill();
        let _ = self.enfant.wait();
    }
}

impl Drop for Moteur {
    fn drop(&mut self) {
        self.tuer();
        // Il nomme les sites bloqués : rien n'en reste une fois le résolveur arrêté.
        let _ = fs::remove_file(self.dossier.join("unbound.log"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_journal_des_sites_bloques_part_avec_le_moteur() {
        let temp = tempfile::tempdir().unwrap();
        let journal = temp.path().join("unbound.log");
        fs::write(&journal, "suivi.exemple.fr. always_null").unwrap();
        let enfant = std::process::Command::new("cmd.exe")
            .args(["/c", "exit"])
            .spawn()
            .unwrap();
        drop(Moteur {
            enfant,
            dossier: temp.path().to_path_buf(),
            inclus: None,
            ipv6: false,
            relances: Vec::new(),
        });
        assert!(!journal.exists());
    }

    #[test]
    fn la_configuration_reste_locale_et_sans_redirection() {
        // Le dossier de l'appli installée a une espace : chaque chemin reste entre guillemets.
        let dossier = Path::new(r"C:\Program Files\Aria-Shield\resolveur");
        let texte = configuration(dossier, true, None);
        for attendu in [
            "directory: \"C:/Program Files/Aria-Shield/resolveur\"",
            "logfile: \"C:/Program Files/Aria-Shield/resolveur/unbound.log\"",
            "auto-trust-anchor-file: \"C:/Program Files/Aria-Shield/resolveur/root.key\"",
            "interface: 127.0.0.1",
            "interface: ::1",
            "prefer-ip4: yes",
            "local-data: \"check.aria-shield.test. 60 IN A 192.0.2.53\"",
            "control-enable: no",
        ] {
            assert!(texte.contains(attendu), "{attendu}\n{texte}");
        }
        assert!(!texte.contains("{{") && !texte.contains("forward-zone:") && !texte.contains("include:"));
    }

    #[test]
    fn sans_ipv6_rien_n_ecoute_sur_deux_points_un_et_le_blocage_s_inclut() {
        let dossier = Path::new(r"C:\d");
        let texte = configuration(dossier, false, Some(&dossier.join("blocage.conf")));
        assert!(!texte.contains("::1"));
        assert!(texte.contains("do-ip6: no"));
        assert!(texte.contains("\ninclude: \"C:/d/blocage.conf\"\n"));
    }

    #[test]
    fn la_cle_racine_est_celle_de_l_iana() {
        assert!(
            CLE_RACINE.contains("38696 8 2 683D2D0ACB8C9B712A1948B27F741219298D0A450D612C483AF444A4C0FB2B16")
        );
    }

    #[test]
    fn un_moteur_qui_n_est_pas_le_bon_ne_se_lance_pas() {
        let temp = tempfile::tempdir().unwrap();
        let faux = temp.path().join("unbound.exe");
        std::fs::write(&faux, b"pas unbound").unwrap();
        assert!(moteur_verifie(&faux).unwrap_err().contains("empreinte"));
        assert!(moteur_verifie(&temp.path().join("absent.exe")).is_err());
    }
}
