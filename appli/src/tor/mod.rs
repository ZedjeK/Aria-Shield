//! Tor Browser : installé dans le dossier de données depuis l'installeur livré avec l'appli, mis à jour depuis le
//! site du Tor Project, toujours après vérification de sa signature. Tout se fait sans droits : Tor Browser ne tourne
//! jamais en administrateur.

pub mod openpgp;

use std::fs::{self, File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use aria_coeur::http;
use serde::Serialize;
use serde_json::Value;

/// La version livrée avec l'appli (build.ps1 la télécharge et la vérifie).
pub const VERSION_LIVREE: &str = "16.0.4";
const INSTALLEUR: &str = "tor-browser-installer.exe";
const INDEX: &str = "https://aus1.torproject.org/torbrowser/update_3/release/downloads.json";
/// Les seuls sites d'où un installeur se télécharge.
const SOURCES: [&str; 2] = ["https://dist.torproject.org/", "https://archive.torproject.org/"];
const CLE: &[u8] = include_bytes!("../../tor/torbrowser-signing-key.gpg");
/// La clé des développeurs de Tor Browser.
const EMPREINTE: &str = "EF6E286DDA85EA2A4BA7DE684E2C6E8793298290";
const ANNUAIRE: &str = "https://openpgpkey.torproject.org/.well-known/openpgpkey/torproject.org/hu/kounek7zrdx745qydx6p59t9mqjpuhdf";
const TAILLE_MAX: u64 = 400 * 1024 * 1024;
const PETIT_MAX: u64 = 1024 * 1024;
const ATTENTE_INSTALLATION: Duration = Duration::from_secs(600);

/// Ce que la page « Mode Fantôme » montre.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Etat {
    pub installee: Option<String>,
    pub livree: String,
    pub en_marche: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parution {
    pub version: String,
    pub installeur: String,
    pub signature: String,
}

/// Les données de navigation d'une installation de Tor Browser : profil, marque-pages, réglages.
fn donnees_navigation(racine: &Path) -> PathBuf {
    racine
        .join("Browser")
        .join("TorBrowser")
        .join("Data")
        .join("Browser")
}

/// Fait passer les données de navigation de l'installation `de` dans l'installation `vers`, d'un bloc (un renommage) : aucun
/// fichier n'est ouvert ni lu. Celles que l'installeur a pu créer dans `vers` sont écartées avant. Sans données dans `de`,
/// rien ne bouge.
fn passer_le_profil(de: &Path, vers: &Path) -> std::io::Result<()> {
    let source = donnees_navigation(de);
    if !source.is_dir() {
        return Ok(());
    }
    let cible = donnees_navigation(vers);
    if cible.exists() {
        fs::remove_dir_all(&cible)?;
    }
    if let Some(parent) = cible.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(source, cible)
}

/// La version d'un Tor Browser installé dans `dossier`.
fn version_installee(dossier: &Path) -> Option<String> {
    let texte = fs::read_to_string(dossier.join("Browser").join("tbb_version.json")).ok()?;
    let valeur: Value = serde_json::from_str(&texte).ok()?;
    valeur.get("version")?.as_str().map(str::to_owned)
}

/// `a` est-elle plus récente que `b` ? Comparaison nombre par nombre.
#[must_use]
pub fn plus_recente(a: &str, b: &str) -> bool {
    let nombres = |v: &str| {
        v.split('.')
            .map(|n| n.parse::<u64>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    let (mut a, mut b) = (nombres(a), nombres(b));
    let longueur = a.len().max(b.len());
    a.resize(longueur, 0);
    b.resize(longueur, 0);
    a > b
}

/// Refuse `posee` si elle est plus ancienne que `attendue`. Une signature dit qui a fait l'installeur, pas s'il est à
/// jour : une ancienne version authentique, avec ses failles connues, passerait sans ce contrôle.
fn sans_retour_en_arriere(posee: &str, attendue: &str) -> Result<(), String> {
    if plus_recente(attendue, posee) {
        return Err(format!(
            "Tor Browser {posee} est plus ancien que la version {attendue} attendue : rien n'est remplacé"
        ));
    }
    Ok(())
}

/// La parution Windows annoncée par l'index du Tor Project.
///
/// # Errors
/// L'index est illisible, ou ses adresses ne sont pas celles du Tor Project.
pub fn lire_index(texte: &str) -> Result<Parution, String> {
    let illisible = || "index de Tor illisible".to_owned();
    let index: Value = serde_json::from_str(texte).map_err(|_| illisible())?;
    let version = index
        .get("version")
        .and_then(Value::as_str)
        .ok_or_else(illisible)?;
    let chaine = |cle: &str| {
        index
            .pointer(&format!("/downloads/win64/ALL/{cle}"))
            .and_then(Value::as_str)
            .filter(|u| SOURCES.iter().any(|s| u.starts_with(s)))
            .map(str::to_owned)
            .ok_or_else(|| "adresse de téléchargement inattendue dans l'index de Tor".to_owned())
    };
    if version.is_empty() || version.len() > 20 || !version.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return Err(illisible());
    }
    Ok(Parution {
        version: version.to_owned(),
        installeur: chaine("binary")?,
        signature: chaine("sig")?,
    })
}

fn obtenir(url: &str, limite: u64, delai: Duration, vers: &mut impl Write) -> Result<(), String> {
    let echec = |e: String| format!("téléchargement impossible : {e}");
    let mut reponse = http::client(delai)
        .get(url)
        .call()
        .map_err(|e| echec(e.to_string()))?;
    let mut lu = reponse.body_mut().with_config().limit(limite).reader();
    std::io::copy(&mut lu, vers)
        .map(drop)
        .map_err(|e| echec(e.to_string()))
}

fn en_memoire(url: &str) -> Result<Vec<u8>, String> {
    let mut octets = Vec::new();
    obtenir(url, PETIT_MAX, Duration::from_secs(20), &mut octets)?;
    Ok(octets)
}

/// La parution du moment.
///
/// # Errors
/// Le site ne répond pas, ou l'index est refusé.
pub fn derniere() -> Result<Parution, String> {
    lire_index(&String::from_utf8_lossy(&en_memoire(INDEX)?))
}

/// Vérifie la signature de `fichier`, avec la clé embarquée, puis avec celle de l'annuaire du Tor Project si la
/// première ne suffit pas (les sous-clés tournent). La primaire reste épinglée dans les deux cas.
fn signe(fichier: &mut File, signature: &[u8]) -> Result<(), String> {
    let epinglee = openpgp::empreinte(EMPREINTE).ok_or_else(|| "empreinte épinglée illisible".to_owned())?;
    let mut essayer = |trousseau: &[u8]| {
        fichier
            .seek(SeekFrom::Start(0))
            .map_err(|e| format!("installeur illisible : {e}"))?;
        openpgp::verifier(trousseau, epinglee, signature, &mut *fichier)
    };
    let refus = match essayer(CLE) {
        Ok(()) => return Ok(()),
        Err(e) => e,
    };
    match en_memoire(ANNUAIRE) {
        Ok(fraiche) => essayer(&fraiche),
        Err(_) => Err(refus),
    }
}

/// L'installeur vérifié, tenu ouvert en lecture seule pour qu'il ne change pas avant de s'exécuter.
fn verifie(installeur: &Path, signature: &[u8]) -> Result<File, String> {
    /// `FILE_SHARE_READ` : personne n'écrit ni ne remplace le fichier contrôlé.
    const LECTURE_SEULE: u32 = 1;
    let mut fichier = OpenOptions::new()
        .read(true)
        .share_mode(LECTURE_SEULE)
        .open(installeur)
        .map_err(|e| format!("l'installeur de Tor Browser manque : réinstalle l'appli ({e})"))?;
    signe(&mut fichier, signature)
        .map_err(|e| format!("installeur de Tor Browser refusé, rien n'est exécuté : {e}"))?;
    Ok(fichier)
}

/// Tor Browser dans le dossier de données.
pub struct Tor {
    dossier: PathBuf,
}

impl Tor {
    /// `donnees` : le dossier de données de l'appli ; Tor y a `TorBrowser\`, comme dans la 0.12.
    #[must_use]
    pub fn new(donnees: &Path) -> Self {
        Self {
            dossier: donnees.join(crate::reprise::DOSSIER_TOR),
        }
    }

    fn firefox(&self) -> PathBuf {
        self.dossier.join("Browser").join("firefox.exe")
    }

    #[must_use]
    pub fn etat(&self) -> Etat {
        let installee = version_installee(&self.dossier);
        Etat {
            en_marche: installee.is_some() && en_marche(&self.dossier),
            installee,
            livree: VERSION_LIVREE.to_owned(),
        }
    }

    /// Exécute un installeur déjà vérifié, sans fenêtre, vers `cible`.
    fn executer(installeur: &Path, cible: &Path) -> Result<(), String> {
        let echec = |e: String| format!("l'installation de Tor Browser a échoué : {e}");
        // `/D=` doit venir en dernier, sans guillemets : c'est la règle des installeurs NSIS.
        let mut enfant = Command::new(installeur)
            .raw_arg("/S")
            .raw_arg(format!("/D={}", cible.display()))
            .spawn()
            .map_err(|e| echec(e.to_string()))?;
        let limite = Instant::now() + ATTENTE_INSTALLATION;
        loop {
            match enfant.try_wait().map_err(|e| echec(e.to_string()))? {
                Some(code) if code.success() => break,
                Some(code) => return Err(echec(format!("code {code}"))),
                None if Instant::now() > limite => {
                    let _ = enfant.kill();
                    return Err(echec("délai dépassé".to_owned()));
                }
                None => std::thread::sleep(Duration::from_millis(500)),
            }
        }
        version_installee(cible)
            .map(drop)
            .ok_or_else(|| echec("rien n'a été installé".to_owned()))
    }

    /// Installe `installeur` à la place de ce qui est là, en gardant le profil. L'ancien ne disparaît qu'une fois le
    /// nouveau en place. `attendue` : la version que l'installeur doit au moins contenir.
    fn poser(&self, installeur: &Path, signature: &[u8], attendue: &str) -> Result<(), String> {
        if en_marche(&self.dossier) {
            return Err("ferme Tor Browser, puis recommence".to_owned());
        }
        let echec = |e: std::io::Error| format!("Tor Browser n'a pas pu être remplacé : {e}");
        let neuf = self.dossier.with_extension("neuf");
        let ancien = self.dossier.with_extension("ancien");
        for reste in [&neuf, &ancien] {
            if reste.exists() {
                fs::remove_dir_all(reste).map_err(echec)?;
            }
        }
        let controle = verifie(installeur, signature)?;
        Self::executer(installeur, &neuf)?;
        drop(controle);
        if let Err(e) = sans_retour_en_arriere(&version_installee(&neuf).unwrap_or_default(), attendue) {
            let _ = fs::remove_dir_all(&neuf);
            return Err(e);
        }
        if !self.dossier.exists() {
            return fs::rename(&neuf, &self.dossier).map_err(echec);
        }
        // Le profil (marque-pages, réglages) passe de l'ancien au neuf, d'un bloc : aucun de ses fichiers n'est ouvert.
        passer_le_profil(&self.dossier, &neuf).map_err(echec)?;
        // Dès ici, le profil est dans la neuve : si la suite échoue, il retourne d'où il vient. Sinon la prochaine
        // tentative effacerait la neuve, et ses marque-pages avec elle.
        if let Err(e) = fs::rename(&self.dossier, &ancien) {
            let _ = passer_le_profil(&neuf, &self.dossier);
            return Err(echec(e));
        }
        if let Err(e) = fs::rename(&neuf, &self.dossier) {
            let _ = fs::rename(&ancien, &self.dossier);
            let _ = passer_le_profil(&neuf, &self.dossier);
            return Err(echec(e));
        }
        let _ = fs::remove_dir_all(&ancien);
        Ok(())
    }

    /// Installe la version livrée avec l'appli, posée à côté de l'exe dans `programme`.
    ///
    /// # Errors
    /// Une version plus récente est là, l'installeur manque ou sa signature est refusée, ou l'installation échoue.
    pub fn installer_livree(&self, programme: &Path) -> Result<(), String> {
        if let Some(installee) = version_installee(&self.dossier) {
            sans_retour_en_arriere(VERSION_LIVREE, &installee)?;
        }
        let installeur = programme.join(INSTALLEUR);
        let signature = fs::read(programme.join(format!("{INSTALLEUR}.asc")))
            .map_err(|e| format!("la signature de l'installeur manque : réinstalle l'appli ({e})"))?;
        self.poser(&installeur, &signature, VERSION_LIVREE)
    }

    /// Télécharge `parution` dans `cache`, la vérifie, puis l'installe.
    ///
    /// # Errors
    /// Parution pas plus récente, téléchargement, signature ou installation refusés : la version d'avant reste.
    pub fn mettre_a_jour(&self, parution: &Parution, cache: &Path) -> Result<(), String> {
        let actuelle = version_installee(&self.dossier).unwrap_or_else(|| VERSION_LIVREE.to_owned());
        if !plus_recente(&parution.version, &actuelle) {
            return Err(format!("Tor Browser {actuelle} est déjà à jour"));
        }
        let echec = |e: std::io::Error| format!("téléchargement impossible : {e}");
        fs::create_dir_all(cache).map_err(echec)?;
        let installeur = cache.join(INSTALLEUR);
        let signature = en_memoire(&parution.signature)?;
        let mut fichier = File::create(&installeur).map_err(echec)?;
        obtenir(
            &parution.installeur,
            TAILLE_MAX,
            Duration::from_secs(1800),
            &mut fichier,
        )?;
        fichier.sync_all().map_err(echec)?;
        drop(fichier);
        let pose = self.poser(&installeur, &signature, &parution.version);
        let _ = fs::remove_file(&installeur);
        pose
    }

    /// Ouvre Tor Browser.
    ///
    /// # Errors
    /// Il n'est pas installé, ou Windows ne le lance pas.
    pub fn lancer(&self) -> Result<(), String> {
        let firefox = self.firefox();
        if !firefox.is_file() {
            return Err("Tor Browser n'est pas installé".to_owned());
        }
        Command::new(&firefox)
            .current_dir(self.dossier.join("Browser"))
            .spawn()
            .map(drop)
            .map_err(|e| format!("Tor Browser ne se lance pas : {e}"))
    }
}

/// Un `firefox.exe` de `dossier` tourne-t-il ?
#[allow(unsafe_code)]
fn en_marche(dossier: &Path) -> bool {
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows::core::PWSTR;

    let debut = format!("{}\\", dossier.display()).to_lowercase();
    // SAFETY : une photo des processus, fermée ci-dessous.
    let Ok(photo) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return false;
    };
    let mut entree = PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).unwrap_or(0),
        ..Default::default()
    };
    let mut trouve = false;
    // SAFETY : la photo est ouverte et l'entrée annonce sa taille.
    let mut suivant = unsafe { Process32FirstW(photo, &raw mut entree) };
    while suivant.is_ok() && !trouve {
        let nom: Vec<u16> = entree.szExeFile.iter().copied().take_while(|c| *c != 0).collect();
        if String::from_utf16_lossy(&nom).eq_ignore_ascii_case("firefox.exe")
            // SAFETY : droit de lecture minimal sur un processus de la photo.
            && let Ok(processus) =
                unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, entree.th32ProcessID) }
        {
            let mut chemin = [0_u16; 1024];
            let mut longueur = 1024_u32;
            // SAFETY : un tampon local et sa taille.
            let lu = unsafe {
                QueryFullProcessImageNameW(
                    processus,
                    PROCESS_NAME_WIN32,
                    PWSTR(chemin.as_mut_ptr()),
                    &raw mut longueur,
                )
            };
            // SAFETY : la poignée ouverte ci-dessus.
            let _ = unsafe { CloseHandle(processus) };
            if lu.is_ok() {
                let complet =
                    std::ffi::OsString::from_wide(chemin.get(..longueur as usize).unwrap_or_default());
                trouve = complet.to_string_lossy().to_lowercase().starts_with(&debut);
            }
        }
        // SAFETY : idem.
        suivant = unsafe { Process32NextW(photo, &raw mut entree) };
    }
    // SAFETY : la photo ouverte ci-dessus.
    let _ = unsafe { CloseHandle(photo) };
    trouve
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_version_livree_est_celle_que_le_build_telecharge() {
        let build = include_str!("../../../build.ps1");
        assert!(build.contains(&format!("$versionTor = '{VERSION_LIVREE}'")));
    }

    #[test]
    fn les_versions_se_comparent_nombre_par_nombre() {
        assert!(plus_recente("15.0.25", "15.0.24"));
        assert!(plus_recente("16.0", "15.9.9"));
        assert!(plus_recente("15.0.100", "15.0.24"));
        assert!(!plus_recente("15.0", "15.0.0"));
        assert!(!plus_recente("14.5.10", "15.0.1"));
    }

    #[test]
    fn l_index_ne_mene_que_chez_le_tor_project() {
        let index = |binaire: &str| {
            format!(
                r#"{{"version":"15.0.25","downloads":{{"win64":{{"ALL":{{"binary":"{binaire}","sig":"https://dist.torproject.org/x.asc"}}}}}}}}"#
            )
        };
        let bonne = lire_index(&index("https://dist.torproject.org/x.exe")).unwrap();
        assert_eq!(bonne.version, "15.0.25");
        for faux in [
            "http://dist.torproject.org/x.exe",
            "https://dist.torproject.org.exemple.net/x.exe",
            "https://exemple.net/x.exe",
        ] {
            assert!(lire_index(&index(faux)).is_err(), "{faux}");
        }
        assert!(lire_index("<html>").is_err());
        assert!(lire_index(r#"{"version":"../x"}"#).is_err());
    }

    #[test]
    fn sans_tor_installe_l_etat_le_dit_et_rien_ne_se_lance() {
        let temp = tempfile::tempdir().unwrap();
        let tor = Tor::new(temp.path());
        assert_eq!(tor.etat().installee, None);
        assert_eq!(tor.etat().livree, VERSION_LIVREE);
        assert!(tor.lancer().is_err());
    }

    #[test]
    fn un_installeur_altere_ou_absent_n_est_jamais_execute() {
        let temp = tempfile::tempdir().unwrap();
        let tor = Tor::new(temp.path());
        let programme = temp.path().join("programme");
        fs::create_dir_all(&programme).unwrap();
        assert!(tor.installer_livree(&programme).unwrap_err().contains("manque"));
        fs::write(programme.join(INSTALLEUR), b"pas un installeur").unwrap();
        fs::write(programme.join(format!("{INSTALLEUR}.asc")), b"pas une signature").unwrap();
        let refus = tor.installer_livree(&programme).unwrap_err();
        assert!(refus.contains("refusé"), "{refus}");
        assert!(!temp.path().join("TorBrowser").exists());
    }

    #[test]
    fn une_version_plus_ancienne_ne_remplace_jamais_la_presente() {
        assert!(sans_retour_en_arriere("15.0.24", "15.0.25").is_err());
        assert!(sans_retour_en_arriere("", "15.0.25").is_err());
        assert!(sans_retour_en_arriere("15.0.25", "15.0.25").is_ok());
        assert!(sans_retour_en_arriere("15.0.26", "15.0.25").is_ok());

        let temp = tempfile::tempdir().unwrap();
        let navigateur = temp.path().join("TorBrowser").join("Browser");
        fs::create_dir_all(&navigateur).unwrap();
        fs::write(navigateur.join("tbb_version.json"), r#"{"version":"99.0.2"}"#).unwrap();
        let tor = Tor::new(temp.path());
        let cache = temp.path().join("cache");
        for version in ["99.0.1", "99.0.2"] {
            let parution = Parution {
                version: version.to_owned(),
                installeur: "https://dist.torproject.org/x.exe".to_owned(),
                signature: "https://dist.torproject.org/x.asc".to_owned(),
            };
            let refus = tor.mettre_a_jour(&parution, &cache).unwrap_err();
            assert!(refus.contains("déjà à jour"), "{refus}");
        }
        assert!(!cache.exists(), "le refus vient avant tout téléchargement");
        assert!(
            tor.installer_livree(temp.path())
                .unwrap_err()
                .contains("plus ancien")
        );
    }

    /// Une installation factice avec un profil factice : de faux octets, jamais de vraies données de navigation.
    fn installation_factice(racine: &Path, fichiers: &[(&str, &[u8])]) {
        let profil = donnees_navigation(racine).join("profile.default");
        for (nom, contenu) in fichiers {
            let chemin = profil.join(nom);
            fs::create_dir_all(chemin.parent().unwrap()).unwrap();
            fs::write(chemin, contenu).unwrap();
        }
    }

    #[test]
    fn le_profil_suit_dans_l_installation_neuve() {
        let temp = tempfile::tempdir().unwrap();
        let (ancien, neuf) = (temp.path().join("ancien"), temp.path().join("neuf"));
        installation_factice(
            &ancien,
            &[
                ("places.sqlite", b"faux octets 1"),
                ("extensions/x.xpi", b"faux octets 2"),
            ],
        );
        // L'installeur a créé son propre profil, vide : il ne doit pas survivre.
        installation_factice(&neuf, &[("prefs.js", b"profil neuf")]);
        passer_le_profil(&ancien, &neuf).unwrap();
        let profil = donnees_navigation(&neuf).join("profile.default");
        assert_eq!(fs::read(profil.join("places.sqlite")).unwrap(), b"faux octets 1");
        assert_eq!(
            fs::read(profil.join("extensions/x.xpi")).unwrap(),
            b"faux octets 2"
        );
        assert!(!profil.join("prefs.js").exists());
        assert!(
            !donnees_navigation(&ancien).exists(),
            "le profil a changé d'installation, il n'est pas copié"
        );
    }

    #[test]
    fn sans_profil_dans_l_ancienne_installation_rien_ne_bouge() {
        let temp = tempfile::tempdir().unwrap();
        let (ancien, neuf) = (temp.path().join("ancien"), temp.path().join("neuf"));
        fs::create_dir_all(ancien.join("Browser")).unwrap();
        installation_factice(&neuf, &[("prefs.js", b"profil neuf")]);
        passer_le_profil(&ancien, &neuf).unwrap();
        let profil = donnees_navigation(&neuf).join("profile.default");
        assert_eq!(fs::read(profil.join("prefs.js")).unwrap(), b"profil neuf");
    }

    #[test]
    fn le_profil_revient_d_ou_il_vient() {
        // Le chemin d'un échec en cours d'installation : le profil retourne dans l'ancienne, intact.
        let temp = tempfile::tempdir().unwrap();
        let (ancien, neuf) = (temp.path().join("ancien"), temp.path().join("neuf"));
        installation_factice(&ancien, &[("places.sqlite", b"faux octets 1")]);
        fs::create_dir_all(neuf.join("Browser")).unwrap();
        passer_le_profil(&ancien, &neuf).unwrap();
        passer_le_profil(&neuf, &ancien).unwrap();
        let profil = donnees_navigation(&ancien).join("profile.default");
        assert_eq!(fs::read(profil.join("places.sqlite")).unwrap(), b"faux octets 1");
        assert!(!donnees_navigation(&neuf).exists());
    }

    #[test]
    fn la_version_installee_se_lit_dans_son_dossier() {
        let temp = tempfile::tempdir().unwrap();
        let navigateur = temp.path().join("TorBrowser").join("Browser");
        fs::create_dir_all(&navigateur).unwrap();
        fs::write(navigateur.join("tbb_version.json"), r#"{"version":"15.0.24"}"#).unwrap();
        assert_eq!(Tor::new(temp.path()).etat().installee.as_deref(), Some("15.0.24"));
    }
}
