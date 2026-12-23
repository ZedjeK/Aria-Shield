//! Ce que la 0.12 a laissé (docs/FICHE.md). Les fichiers du dossier de données se rangent par le socle
//! ([`restes`]). Le reste vit là où le socle ne va pas : la tâche planifiée, la copie dans Program Files et le dossier
//! système `%ProgramData%\AriaShield`, retirés par l'opération élevée [`retirer_eleve`], et les clés de notification
//! du registre, retirées sans droits par [`retirer_notifications`]. Uniquement des noms fixes : rien de ce que
//! l'interface envoie ne choisit une cible.

use std::fs;
use std::path::{Path, PathBuf};

use aria_coeur::ancienne_version::Restes;
use aria_coeur::canal::Client;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::bascule::{BOUCLE_V4, BOUCLE_V6, Carte, Photo};

/// Le nom de l'opération élevée.
pub const OPERATION: &str = "retirer-ancienne-version";

const DOSSIER: &str = "Aria Shield";
const EXE: &str = "Aria-Shield.exe";
const TACHE: &str = r"\Aria Shield\Démarrage";
/// Le dossier système de la 0.12, sous ProgramData. Les premiers essais de cette version l'ont aussi utilisé, avant
/// que le résolveur passe dans le dossier de l'appli installée (#70).
const DOSSIER_SYSTEME: &str = "AriaShield";
/// Ce que la 0.12 et ces essais y écrivaient : Unbound, sa configuration, sa clé racine, ses journaux et la liste de
/// blocage. Les fichiers provisoires (`.tmp`) y sont aussi à eux.
const FICHIERS_SYSTEME: [&str; 8] = [
    "unbound.exe",
    "unbound.conf",
    "root.key",
    "unbound.log",
    "unbound-console.log",
    "blocage.conf",
    "blocage.txt",
    "blocage.json",
];
/// Les photos du DNS d'origine (0.12, puis ces essais). Restée là, une photo dit qu'un DNS n'a pas été rendu : le
/// dossier se garde.
const PHOTOS: [&str; 2] = [PHOTO_012, "dns-origine.json"];
const PHOTO_012: &str = "dns-backup.json";
/// Une photo tient en quelques Ko ; au-delà, ce n'en est pas une.
const PHOTO_MAX: u64 = 1024 * 1024;

/// La photo du DNS telle que la 0.12 l'écrivait. Go écrit `null` pour une liste vide.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Photo012 {
    #[serde(default)]
    ipv6: bool,
    adapters: Vec<Carte012>,
    #[serde(default)]
    policy_existed: bool,
    #[serde(default)]
    policy_value: u32,
}

#[derive(Deserialize)]
struct Carte012 {
    #[serde(default)]
    alias: String,
    #[serde(default)]
    guid: String,
    #[serde(default, rename = "staticV4")]
    statique_v4: Option<Vec<String>>,
    #[serde(default, rename = "staticV6")]
    statique_v6: Option<Vec<String>>,
}

/// Convertit la photo de la 0.12. Une carte sans identifiant valable est laissée de côté ; seules des adresses IP
/// passent, jamais la boucle locale : la remettre couperait Internet.
fn convertir_la_photo(texte: &[u8]) -> Option<Photo> {
    let lue: Photo012 = serde_json::from_slice(texte).ok()?;
    let adresses = |liste: Option<Vec<String>>, v6: bool| -> Vec<String> {
        liste
            .unwrap_or_default()
            .iter()
            .filter_map(|s| s.trim_end_matches('\0').parse::<std::net::IpAddr>().ok())
            .filter(|a| a.is_ipv6() == v6)
            .map(|a| a.to_string())
            .filter(|s| s != BOUCLE_V4 && s != BOUCLE_V6)
            .collect()
    };
    let cartes: Vec<Carte> = lue
        .adapters
        .into_iter()
        .filter(|c| crate::bascule::windows::guid_de(&c.guid).is_some())
        .map(|c| Carte {
            guid: c.guid.to_uppercase(),
            nom: c.alias,
            statique_v4: adresses(c.statique_v4, false),
            statique_v6: adresses(c.statique_v6, true),
            serveurs: Vec::new(),
        })
        .collect();
    (!cartes.is_empty()).then_some(Photo {
        ipv6: lue.ipv6,
        cartes,
        politique: lue.policy_existed.then_some(lue.policy_value),
    })
}

/// La photo du DNS laissée par une 0.12 arrêtée net, avec son chemin. Elle ne se lit que dans un dossier réservé aux
/// administrateurs : ailleurs, n'importe quel programme aurait pu y écrire ses propres serveurs.
#[must_use]
pub fn photo_du_dns() -> Option<(PathBuf, Photo)> {
    let dossier = dossier_systeme()?;
    let chemin = dossier.join(PHOTO_012);
    let infos = fs::symlink_metadata(&chemin).ok()?;
    if !infos.is_file() || infos.len() > PHOTO_MAX || systeme::droits_ouverts(&dossier).is_some() {
        return None;
    }
    let photo = convertir_la_photo(&fs::read(&chemin).ok()?)?;
    Some((chemin, photo))
}

/// Les fichiers de la 0.12 dans le dossier de données : son journal et le profil de son moteur d'affichage.
#[must_use]
pub fn restes() -> Restes {
    Restes {
        dans_le_dossier: ["aria.log", "aria.log.1", "webview"].map(str::to_owned).to_vec(),
        ailleurs: Vec::new(),
        demarrage: Vec::new(),
    }
}

/// Le dossier de la copie que la 0.12 lançait à l'ouverture de session, demandé à Windows et non à
/// l'environnement.
fn dossier_installe() -> Option<PathBuf> {
    aria_coeur::reserve::windows::programmes()
        .ok()
        .map(|programmes| programmes.join(DOSSIER))
}

/// La 0.12 avait-elle sa copie dans Program Files (« Démarrer avec Windows » coché) ?
#[must_use]
pub fn copie_installee() -> bool {
    dossier_installe().is_some_and(|dossier| dossier.join(EXE).is_file())
}

/// Le dossier système de la 0.12, demandé à Windows et non à l'environnement.
fn dossier_systeme() -> Option<PathBuf> {
    program_data().ok().map(|dossier| dossier.join(DOSSIER_SYSTEME))
}

/// Le dossier système de la 0.12 est-il encore là ? Sans droits, il ne se lit pas : un refus dit aussi qu'il existe.
#[must_use]
pub fn dossier_systeme_present() -> bool {
    dossier_systeme().is_some_and(|dossier| match fs::symlink_metadata(&dossier) {
        Ok(_) => true,
        Err(e) => e.kind() == std::io::ErrorKind::PermissionDenied,
    })
}

/// `%ProgramData%`, demandé à Windows et non à l'environnement.
///
/// # Errors
/// Windows ne connaît pas ce dossier.
pub(crate) fn program_data() -> Result<PathBuf, String> {
    systeme::program_data()
}

/// Un fichier que la 0.12 écrivait dans son dossier système.
fn est_un_fichier_systeme(nom: &str) -> bool {
    let nom = nom.to_lowercase();
    FICHIERS_SYSTEME.contains(&nom.as_str()) || nom.ends_with(".tmp")
}

/// Range le dossier système de la 0.12 et rend la ligne qui le dit. `droits_ouverts` : pourquoi le dossier ou un de
/// ses parents n'est pas réservé aux administrateurs, s'il ne l'est pas. Dans ce cas, ou s'il garde une photo du DNS,
/// rien n'y est retiré. Sinon, seuls les fichiers connus partent, jamais un sous-dossier, puis le dossier s'il est
/// vide.
fn ranger_le_dossier_systeme(dossier: &Path, droits_ouverts: Option<String>) -> String {
    let nom = dossier.display();
    match fs::symlink_metadata(dossier) {
        Ok(infos) if infos.is_dir() => {}
        Ok(_) => return format!("« {nom} » reste : ce n'est pas un vrai dossier, rien n'y est retiré"),
        Err(e) => return format!("« {nom} » reste : il ne se lit pas ({e})"),
    }
    if let Some(raison) = droits_ouverts {
        return format!(
            "« {nom} » reste : ses droits ne sont pas réservés aux administrateurs ({raison}), rien n'y est retiré ; \
             supprime-le toi-même si tu n'en as plus besoin"
        );
    }
    if let Some(photo) = PHOTOS.iter().find(|photo| dossier.join(photo).exists()) {
        let que_faire = if *photo == PHOTO_012 {
            "clique « Tout restaurer » sur l'Accueil pour rendre ce DNS, puis réessaie"
        } else {
            "vérifie le DNS de tes cartes réseau avant de le supprimer"
        };
        return format!(
            "« {nom} » reste : il garde une photo du DNS d'origine qui n'a pas été rendue ({photo}) ; {que_faire}"
        );
    }
    let entrees = match fs::read_dir(dossier) {
        Ok(entrees) => entrees,
        Err(e) => return format!("« {nom} » reste : il ne se lit pas ({e})"),
    };
    let mut autres = 0_usize;
    let mut refus = Vec::new();
    for entree in entrees {
        let Ok(entree) = entree else {
            autres += 1;
            continue;
        };
        let fichier = entree.file_type().is_ok_and(|genre| genre.is_file());
        let nom_entree = entree.file_name().to_string_lossy().into_owned();
        if fichier && est_un_fichier_systeme(&nom_entree) {
            if let Err(e) = fs::remove_file(entree.path()) {
                refus.push(format!("{nom_entree} ({e})"));
            }
        } else {
            autres += 1;
        }
    }
    if !refus.is_empty() {
        return format!(
            "« {nom} » reste en partie, ferme la 0.12 puis réessaie : {}",
            refus.join(", ")
        );
    }
    if autres > 0 {
        return format!(
            "fichiers de la 0.12 retirés de « {nom} » ; {autres} élément(s) qui ne sont pas à elle restent"
        );
    }
    match fs::remove_dir(dossier) {
        Ok(()) => format!("dossier système de la 0.12 retiré (« {nom} »)"),
        Err(e) => format!("le dossier vide « {nom} » reste : {e}"),
    }
}

/// Un fichier que la 0.12 écrivait dans son dossier de Program Files.
fn est_un_de_ses_fichiers(nom: &str) -> bool {
    let nom = nom.to_lowercase();
    nom == EXE.to_lowercase()
        || nom == "tache.xml"
        || (nom.starts_with("aria-shield-") && nom.ends_with(".tmp"))
}

/// Retire de `dossier` les fichiers connus de la 0.12, puis le dossier s'il est vide. Jamais de suppression
/// récursive : ce qui n'est pas à elle reste, et se dit.
///
/// # Errors
/// Le dossier est un lien, ne se lit pas, ou un de ses fichiers ne se retire pas.
fn retirer_la_copie(dossier: &Path) -> Result<Vec<String>, String> {
    let illisible = |e: std::io::Error| format!("le dossier de la 0.12 ne se lit pas : {e}");
    if !fs::symlink_metadata(dossier).map_err(illisible)?.is_dir() {
        return Err(
            "le dossier de la 0.12 dans Program Files n'est pas un vrai dossier : rien n'est retiré"
                .to_owned(),
        );
    }
    let mut autres = 0_usize;
    for entree in fs::read_dir(dossier).map_err(illisible)? {
        let entree = entree.map_err(illisible)?;
        let fichier = entree.file_type().map_err(illisible)?.is_file();
        if fichier && est_un_de_ses_fichiers(&entree.file_name().to_string_lossy()) {
            fs::remove_file(entree.path())
                .map_err(|e| format!("la copie de la 0.12 ne se retire pas, ferme-la puis réessaie : {e}"))?;
        } else {
            autres += 1;
        }
    }
    if autres > 0 {
        return Ok(vec![format!(
            "copie de la 0.12 retirée de Program Files ; {autres} élément(s) qui ne sont pas à elle restent"
        )]);
    }
    fs::remove_dir(dossier).map_err(|e| format!("le dossier vide de la 0.12 reste : {e}"))?;
    Ok(vec!["copie de la 0.12 retirée de Program Files".to_owned()])
}

#[cfg(windows)]
mod systeme {
    use std::process::Command;

    use windows::Win32::Foundation::{FWP_E_PROVIDER_NOT_FOUND, HANDLE};
    use windows::Win32::NetworkManagement::WindowsFilteringPlatform::{
        FWPM_PROVIDER0, FwpmEngineClose0, FwpmEngineOpen0, FwpmFreeMemory0, FwpmProviderGetByKey0,
    };
    use windows::Win32::System::Rpc::RPC_C_AUTHN_WINNT;
    use windows::core::{GUID, PCWSTR};

    /// La clé fixe sous laquelle la 0.12 inscrivait son verrou au démarrage dans le pare-feu.
    static VERROU: GUID = GUID::from_u128(0xf77dc011_7581_4d38_bde6_cce478bb9dfb);
    /// Le verrou au démarrage de la 0.12 est-il posé ? Demande les droits administrateur.
    #[allow(unsafe_code)]
    pub fn verrou_pose() -> Result<bool, String> {
        let echec = |code: u32| format!("le pare-feu de Windows ne répond pas (erreur {code:#010x})");
        let mut moteur = HANDLE::default();
        // SAFETY : aucun nom de serveur, ni identité, ni session ; `moteur` est une variable locale que Windows
        // remplit, fermée plus bas.
        let code = unsafe { FwpmEngineOpen0(PCWSTR::null(), RPC_C_AUTHN_WINNT, None, None, &raw mut moteur) };
        if code != 0 {
            return Err(echec(code));
        }
        let mut fournisseur: *mut FWPM_PROVIDER0 = std::ptr::null_mut();
        // SAFETY : `moteur` vient d'être ouvert, la clé est une constante, `fournisseur` reçoit un pointeur alloué
        // par Windows et libéré juste après.
        let code = unsafe { FwpmProviderGetByKey0(moteur, &raw const VERROU, &raw mut fournisseur) };
        if !fournisseur.is_null() {
            // SAFETY : le pointeur vient de `FwpmProviderGetByKey0` et ne sert plus ensuite.
            unsafe { FwpmFreeMemory0((&raw mut fournisseur).cast()) };
        }
        // SAFETY : `moteur` a été ouvert ci-dessus et n'est plus utilisé après.
        let _ = unsafe { FwpmEngineClose0(moteur) };
        match code {
            0 => Ok(true),
            c if c == FWP_E_PROVIDER_NOT_FOUND.0.cast_unsigned() => Ok(false),
            c => Err(echec(c)),
        }
    }

    /// `schtasks.exe` de System32, jamais cherché dans le PATH, sans fenêtre.
    #[allow(unsafe_code)]
    pub fn schtasks() -> Result<Command, String> {
        let system32 = crate::systeme::system32().ok_or("le dossier système de Windows est introuvable")?;
        Ok(crate::systeme::commande(&system32.join("schtasks.exe")))
    }

    /// `%ProgramData%`, demandé à Windows.
    #[allow(unsafe_code)]
    pub fn program_data() -> Result<std::path::PathBuf, String> {
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::UI::Shell::{FOLDERID_ProgramData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

        // SAFETY : un identifiant de dossier connu, pour le compte courant ; la chaîne rendue est libérée ci-dessous.
        let chemin = unsafe { SHGetKnownFolderPath(&FOLDERID_ProgramData, KF_FLAG_DEFAULT, None) }
            .map_err(|e| format!("le dossier ProgramData est introuvable : {e}"))?;
        // SAFETY : chaîne terminée par un zéro, rendue par Windows.
        let texte = unsafe { chemin.to_string() };
        // SAFETY : libérée une seule fois, comme le demande l'API.
        unsafe { CoTaskMemFree(Some(chemin.as_ptr().cast())) };
        texte
            .map(std::path::PathBuf::from)
            .map_err(|e| format!("le dossier ProgramData est illisible : {e}"))
    }

    /// Pourquoi `dossier`, ou un de ses parents, n'est pas réservé aux administrateurs ; rien s'il l'est.
    pub fn droits_ouverts(dossier: &std::path::Path) -> Option<String> {
        match aria_coeur::reserve::windows::pourquoi_non_reserve(dossier) {
            Ok(raison) => raison,
            Err(e) => Some(format!("droits illisibles : {e}")),
        }
    }
}

#[cfg(not(windows))]
mod systeme {
    use std::process::Command;

    pub fn verrou_pose() -> Result<bool, String> {
        Err("Windows seulement".to_owned())
    }

    pub fn schtasks() -> Result<Command, String> {
        Err("Windows seulement".to_owned())
    }

    pub fn program_data() -> Result<std::path::PathBuf, String> {
        Err("Windows seulement".to_owned())
    }

    pub fn droits_ouverts(_dossier: &std::path::Path) -> Option<String> {
        Some("Windows seulement".to_owned())
    }
}

/// Retire la tâche planifiée de la 0.12, si elle existe.
fn retirer_la_tache() -> Result<bool, String> {
    let lancer = |arguments: &[&str]| {
        systeme::schtasks()?
            .args(arguments)
            .output()
            .map_err(|e| format!("le Planificateur de tâches ne répond pas : {e}"))
    };
    if !lancer(&["/Query", "/TN", TACHE])?.status.success() {
        return Ok(false);
    }
    if !lancer(&["/Delete", "/TN", TACHE, "/F"])?.status.success() {
        return Err("la tâche de démarrage de la 0.12 n'a pas pu être retirée".to_owned());
    }
    Ok(true)
}

/// L'opération élevée : retire la tâche, la copie de Program Files et le dossier système. Elle ne reçoit rien. Sans
/// danger quel que soit le demandeur : au pire, la 0.12 ne démarre plus avec Windows et réinstalle son résolveur à son
/// prochain lancement. Le dossier système ne se range que si ses droits sont réservés aux administrateurs : ses
/// fichiers ne peuvent alors pas avoir été remplacés par un lien.
///
/// # Errors
/// Le verrou au démarrage de la 0.12 est posé (sans elle, plus rien ne le lève à l'ouverture de session), ou Windows
/// refuse un retrait.
pub fn retirer_eleve(_client: &Client, _demande: &Value) -> Result<Value, String> {
    if systeme::verrou_pose()? {
        return Err(
            "le verrou au démarrage de la 0.12 est posé : retire-le d'abord (dans ses Réglages, ou « Aria-Shield.exe \
             --deverrouiller »), sinon plus rien ne rouvrirait Internet à l'ouverture de session"
                .to_owned(),
        );
    }
    let mut faits = Vec::new();
    if retirer_la_tache()? {
        faits.push("tâche de démarrage de la 0.12 retirée".to_owned());
    }
    if let Some(dossier) = dossier_installe().filter(|d| fs::symlink_metadata(d).is_ok()) {
        faits.extend(retirer_la_copie(&dossier)?);
    }
    if let Some(dossier) = dossier_systeme().filter(|_| dossier_systeme_present()) {
        let ouverts = systeme::droits_ouverts(&dossier);
        faits.push(ranger_le_dossier_systeme(&dossier, ouverts));
    }
    Ok(json!(faits))
}

/// Les clés de notification que la 0.12 écrivait sous `HKCU` (service de Wails).
#[cfg(windows)]
mod notifications {
    use std::io;

    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    const CLASSE: &str = r"Software\Classes\AppUserModelId\Aria Shield";
    const CLSID: &str = r"Software\Classes\CLSID\";
    const RACINE: &str = r"Software\Aria Shield";
    /// L'identifiant que la bibliothèque de notifications de la 0.12 partage entre toutes ses applis.
    const PARTAGE: &str = "{0F82E845-CB89-4039-BDBF-67CA33254C76}";

    /// Un identifiant entre accolades : rien d'autre ne s'efface sous `CLSID`.
    pub fn est_un_identifiant(texte: &str) -> bool {
        texte.len() == 38
            && texte.char_indices().all(|(rang, c)| match rang {
                0 => c == '{',
                37 => c == '}',
                9 | 14 | 19 | 24 => c == '-',
                _ => c.is_ascii_hexdigit(),
            })
    }

    pub fn presentes() -> bool {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(CLASSE).is_ok()
    }

    /// La commande inscrite sous `cle` lance-t-elle un exe d'Aria Shield ?
    fn lance_aria_shield(cle: &str) -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(cle)
            .and_then(|c| c.get_value::<String, _>(""))
            .is_ok_and(|commande| commande.to_lowercase().contains(r"\aria-shield.exe"))
    }

    pub fn retirer() -> io::Result<bool> {
        if !presentes() {
            return Ok(false);
        }
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let effacer = |cle: &str| match hkcu.delete_subkey(cle) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
        let propre: Option<String> = hkcu
            .open_subkey(CLASSE)
            .and_then(|c| c.get_value("CustomActivator"))
            .ok()
            .filter(|g: &String| est_un_identifiant(g));
        if let Some(identifiant) = propre {
            effacer(&format!(r"{CLSID}{identifiant}\LocalServer32"))?;
            effacer(&format!("{CLSID}{identifiant}"))?;
        }
        if lance_aria_shield(&format!(r"{CLSID}{PARTAGE}\LocalServer32")) {
            effacer(&format!(r"{CLSID}{PARTAGE}\LocalServer32"))?;
            effacer(&format!("{CLSID}{PARTAGE}"))?;
        }
        effacer(&format!(r"{RACINE}\NotificationCategories"))?;
        effacer(RACINE)?;
        effacer(CLASSE)?;
        Ok(true)
    }
}

#[cfg(not(windows))]
mod notifications {
    pub fn presentes() -> bool {
        false
    }

    pub fn retirer() -> std::io::Result<bool> {
        Ok(false)
    }
}

/// Reste-t-il de la 0.12 quelque chose que le socle ne range pas ?
#[must_use]
pub fn presente() -> bool {
    copie_installee() || dossier_systeme_present() || notifications::presentes()
}

/// Retire les clés de notification de la 0.12 ; `true` s'il y en avait.
///
/// # Errors
/// Le registre refuse.
pub fn retirer_notifications() -> std::io::Result<bool> {
    notifications::retirer()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_restes_declares_passent_le_controle_du_socle() {
        let dossier = aria_coeur::Dossier::a(std::env::temp_dir().join("aria-shield-restes"));
        restes().verifier(&dossier).unwrap();
    }

    #[test]
    fn seuls_les_fichiers_de_la_0_12_sont_retires() {
        let temp = std::env::temp_dir().join(format!("aria-shield-copie-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);
        fs::create_dir_all(temp.join("sous-dossier")).unwrap();
        for nom in ["Aria-Shield.exe", "tache.xml", "Aria-Shield-12.tmp", "a-moi.txt"] {
            fs::write(temp.join(nom), b"x").unwrap();
        }

        let faits = retirer_la_copie(&temp).unwrap();

        assert!(faits.iter().any(|f| f.contains("2 élément")), "{faits:?}");
        assert!(temp.join("a-moi.txt").is_file() && temp.join("sous-dossier").is_dir());
        assert!(!temp.join("Aria-Shield.exe").exists() && !temp.join("tache.xml").exists());
        fs::remove_dir_all(&temp).unwrap();
    }

    /// Un dossier système d'essai, propre à ce test.
    fn dossier_d_essai(nom: &str) -> PathBuf {
        let temp = std::env::temp_dir().join(format!("aria-shield-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);
        fs::create_dir_all(&temp).unwrap();
        temp
    }

    #[test]
    fn le_dossier_systeme_sans_reste_etranger_part_entier() {
        let temp = dossier_d_essai("systeme-entier");
        for nom in [
            "unbound.exe",
            "unbound.conf",
            "root.key",
            "blocage.conf",
            "blocage.tmp",
        ] {
            fs::write(temp.join(nom), b"x").unwrap();
        }

        let ligne = ranger_le_dossier_systeme(&temp, None);

        assert!(ligne.starts_with("dossier système de la 0.12 retiré"), "{ligne}");
        assert!(!temp.exists());
    }

    #[test]
    fn ce_qui_n_est_pas_a_la_0_12_reste_dans_le_dossier_systeme() {
        let temp = dossier_d_essai("systeme-autres");
        fs::create_dir_all(temp.join("sous-dossier")).unwrap();
        for nom in ["unbound.log", "a-moi.txt"] {
            fs::write(temp.join(nom), b"x").unwrap();
        }

        let ligne = ranger_le_dossier_systeme(&temp, None);

        assert!(ligne.contains("2 élément"), "{ligne}");
        assert!(!temp.join("unbound.log").exists());
        assert!(temp.join("a-moi.txt").is_file() && temp.join("sous-dossier").is_dir());
        fs::remove_dir_all(&temp).unwrap();
    }

    #[test]
    fn une_photo_du_dns_garde_le_dossier_systeme_entier() {
        for photo in PHOTOS {
            let temp = dossier_d_essai("systeme-photo");
            fs::write(temp.join(photo), b"{}").unwrap();
            fs::write(temp.join("unbound.conf"), b"x").unwrap();

            let ligne = ranger_le_dossier_systeme(&temp, None);

            assert!(ligne.contains(photo), "{ligne}");
            assert!(temp.join(photo).is_file() && temp.join("unbound.conf").is_file());
            fs::remove_dir_all(&temp).unwrap();
        }
    }

    #[test]
    fn la_photo_du_dns_de_la_0_12_se_convertit() {
        let photo = convertir_la_photo(
            br#"{"created":"2026-12-23T10:09:00+01:00","ipv6":true,"adapters":[
                {"index":4,"alias":"Ethernet","guid":"{0f82e845-cb89-4039-bdbf-67ca33254c76}",
                 "staticV4":["9.9.9.9","127.0.0.1","2620:fe::fe"],"staticV6":["2620:fe::fe","::1"],"servers":["9.9.9.9"]},
                {"index":5,"alias":"Wi-Fi","guid":"{0F82E845-CB89-4039-BDBF-67CA33254C77}",
                 "staticV4":null,"staticV6":[],"servers":null},
                {"index":6,"alias":"Autre","guid":"..\\..\\Services","staticV4":["1.1.1.1"]}],
                "policyExisted":false,"policyValue":0}"#,
        )
        .unwrap();
        assert_eq!(photo.cartes.len(), 2);
        assert_eq!(photo.cartes[0].guid, "{0F82E845-CB89-4039-BDBF-67CA33254C76}");
        assert_eq!(photo.cartes[0].statique_v4, ["9.9.9.9"]);
        assert_eq!(photo.cartes[0].statique_v6, ["2620:fe::fe"]);
        assert!(photo.cartes[1].statique_v4.is_empty());
        assert!(photo.ipv6 && photo.politique.is_none());
    }

    #[test]
    fn une_photo_du_dns_abimee_ou_sans_carte_ne_sert_pas() {
        for texte in [
            &b"{"[..],
            b"{}",
            br#"{"adapters":[]}"#,
            br#"{"adapters":[{"guid":"x","staticV4":["1.1.1.1"]}]}"#,
            br#"{"adapters":[{"guid":3}]}"#,
        ] {
            assert!(
                convertir_la_photo(texte).is_none(),
                "{}",
                String::from_utf8_lossy(texte)
            );
        }
    }

    #[test]
    fn des_droits_ouverts_gardent_le_dossier_systeme_entier() {
        let temp = dossier_d_essai("systeme-droits");
        fs::write(temp.join("unbound.exe"), b"x").unwrap();

        let ligne = ranger_le_dossier_systeme(
            &temp,
            Some("« C:\\ProgramData » : BUILTIN\\Utilisateurs peut le renommer ou le remplacer".to_owned()),
        );

        assert!(ligne.contains("pas réservés aux administrateurs"), "{ligne}");
        assert!(temp.join("unbound.exe").is_file());
        fs::remove_dir_all(&temp).unwrap();
    }

    #[test]
    fn un_dossier_systeme_absent_se_dit_sans_erreur() {
        let temp = std::env::temp_dir().join(format!("aria-shield-systeme-absent-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);

        let ligne = ranger_le_dossier_systeme(&temp, None);

        assert!(ligne.contains("reste : il ne se lit pas"), "{ligne}");
    }

    #[cfg(windows)]
    #[test]
    fn seul_un_identifiant_entre_accolades_designe_une_cle() {
        assert!(notifications::est_un_identifiant(
            "{0F82E845-CB89-4039-BDBF-67CA33254C76}"
        ));
        for faux in [
            "",
            "{..}",
            r"{0F82E845-CB89-4039-BDBF-67CA3325\C76}",
            "0F82E845-CB89-4039-BDBF-67CA33254C76",
        ] {
            assert!(!notifications::est_un_identifiant(faux), "{faux}");
        }
    }
}

#[cfg(all(test, windows))]
mod essais {
    use super::*;

    #[test]
    #[ignore = "écrit dans ProgramData : à jouer dans Windows Sandbox (ARIA_ESSAI_PROGRAMDATA = defaut ou ouvert)"]
    fn le_dossier_systeme_de_la_0_12_se_range_selon_les_droits_de_programdata() {
        assert_eq!(std::env::var("USERNAME").as_deref(), Ok("WDAGUtilityAccount"));
        let phase = std::env::var("ARIA_ESSAI_PROGRAMDATA").unwrap();
        let dossier = dossier_systeme().unwrap();
        assert!(
            !dossier.exists(),
            "l'essai part d'un dossier neuf : « {} »",
            dossier.display()
        );

        // Créé comme la 0.12 le faisait : réservé aux administrateurs, avec ses fichiers.
        crate::resolveur::dossier::preparer_la(&dossier).unwrap();
        for nom in ["unbound.conf", "root.key", "blocage.conf"] {
            fs::write(dossier.join(nom), b"x").unwrap();
        }

        let ouverts = systeme::droits_ouverts(&dossier);
        let ligne = ranger_le_dossier_systeme(&dossier, ouverts.clone());
        println!("phase {phase} : {ligne}");
        match phase.as_str() {
            "defaut" => {
                assert!(ouverts.is_none(), "{ouverts:?}");
                assert!(ligne.starts_with("dossier système de la 0.12 retiré"), "{ligne}");
                assert!(!dossier.exists());
            }
            "ouvert" => {
                assert!(ouverts.is_some());
                assert!(ligne.contains("pas réservés aux administrateurs"), "{ligne}");
                assert!(dossier.join("unbound.conf").is_file());
                fs::remove_dir_all(&dossier).unwrap();
            }
            autre => panic!("phase inconnue : {autre}"),
        }
    }
}
