//! Ranger ce que l'ancienne version d'une appli a laissé, une fois ses données reprises (contrat, « Reprise des
//! données ») : son exe et ses fichiers à la racine du dossier de données, ses dossiers ailleurs (un cache dans
//! `%LOCALAPPDATA%`), ses entrées de démarrage avec Windows sous un autre nom que celui de l'appli.
//!
//! L'appli déclare ces restes ([`Restes`]) ; le socle ne range rien de lui-même. Avec l'accord de l'utilisateur,
//! tout est déplacé dans `sauvegardes\ancienne-version-<date>\` : rien n'est supprimé, tout se restaure à la main.
//! Les entrées de démarrage y sont notées (`demarrage.json`) avant d'être retirées.
//!
//! Garde-fous : rien tant que la reprise n'est pas faite (témoin de [`crate::reprise`]), ni tant qu'un processus
//! tourne depuis un reste ; un nom qui sortirait du dossier, ou que le socle gère (réglages, journal, sauvegardes,
//! cache, secrets, programme), est refusé.
//!
//! Les règles se testent partout ; le registre et la liste des processus ([`windows`]) seulement sous Windows.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::donnees::{
    DOSSIER_CACHE, DOSSIER_PROGRAMME, DOSSIER_SAUVEGARDES, DOSSIER_SECRETS, FICHIER_JOURNAL, FICHIER_RECENTS,
    FICHIER_REGLAGES,
};
use crate::{Dossier, demarrage, installation, journal, reprise};

/// Le début du nom du dossier de rangement, dans `sauvegardes\`.
pub const PREFIXE: &str = "ancienne-version-";

/// Le bilan écrit dans le dossier de rangement.
pub const NOTE: &str = "rangement.json";

/// Les entrées de démarrage retirées, notées dans le dossier de rangement.
pub const NOTE_DEMARRAGE: &str = "demarrage.json";

/// Ce que l'ancienne version a laissé, déclaré par l'appli (`Appli::ancienne_version`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Restes {
    /// Fichiers et dossiers à la racine du dossier de données, par leur nom (`Aria-Vault.exe`, `config.json`).
    pub dans_le_dossier: Vec<String>,
    /// Dossiers ou fichiers hors du dossier de données, par leur chemin complet (`%LOCALAPPDATA%\AriaVault`).
    pub ailleurs: Vec<PathBuf>,
    /// Noms des entrées de démarrage avec Windows (`HKCU\…\Run`) de l'ancienne version, quand ils diffèrent du nom
    /// de l'appli. Celle qui porte le nom de l'appli est reprise par l'exe installé (`demarrage::windows::suivre`).
    pub demarrage: Vec<String>,
}

/// La nature d'un reste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Genre {
    Fichier,
    Dossier,
    Demarrage,
}

/// Un reste encore présent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reste {
    pub genre: Genre,
    /// Le chemin complet ; pour une entrée de démarrage, son nom.
    pub chemin: String,
    /// Pour une entrée de démarrage, la commande qu'elle lance ; sinon vide.
    pub detail: String,
    /// La taille en octets, contenu compris pour un dossier ; 0 pour une entrée de démarrage.
    pub taille: u64,
}

/// Ce que l'interface montre avant de ranger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Apercu {
    /// La reprise des données est faite : le rangement est possible.
    pub reprise_faite: bool,
    /// Les restes encore présents.
    pub restes: Vec<Reste>,
    /// Les processus qui tournent depuis un reste (leur exe) : à fermer avant de ranger.
    pub en_cours: Vec<String>,
    /// Le rangement a déjà été proposé à l'ouverture de la fenêtre : il ne l'est qu'une fois, puis reste dans les
    /// Paramètres.
    pub proposee: bool,
    /// Ce que l'appli veut dire à l'utilisateur avant le rangement (`Appli::avertir_ancienne_version`).
    pub avertissement: Option<String>,
}

/// Le témoin, dans `cache\`, qui dit que le rangement a déjà été proposé à l'ouverture de la fenêtre.
pub const TEMOIN_PROPOSEE: &str = "ancienne-version-proposee";

/// Note que le rangement a été proposé à l'ouverture de la fenêtre : il ne le sera plus de lui-même.
///
/// # Errors
/// L'écriture du témoin dans `cache\`.
pub fn noter_proposee(dossier: &Dossier) -> io::Result<()> {
    fs::create_dir_all(dossier.cache())?;
    fs::write(dossier.cache().join(TEMOIN_PROPOSEE), b"")
}

/// Ce que le rangement a fait.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rangement {
    /// Le dossier où tout est rangé.
    pub dossier: String,
    /// Ce qui a été rangé, une ligne par reste.
    pub ranges: Vec<String>,
    /// Ce qui ne l'a pas été, avec la raison.
    pub non_ranges: Vec<String>,
}

/// Une entrée de démarrage retirée, notée pour pouvoir la remettre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntreeDemarrage {
    pub nom: String,
    pub commande: String,
}

/// Un chemin sous une forme qui se compare, qu'il existe ou non. Le plus long de ses ancêtres qui existe est canonisé
/// (les noms courts comme `RUNNER~1` y sont dépliés), le reste lui est ajouté tel quel ; puis la forme de
/// `installation::chemin_comparable` (minuscules, sans séparateur final), sans le préfixe `\\?\` que Windows met devant
/// un chemin canonisé. Les jonctions et les liens des ancêtres qui existent sont suivis (`fenetre::fichiers` s'en sert
/// pour qu'un chemin accordé ne mène pas ailleurs).
pub(crate) fn comparable(chemin: &Path) -> String {
    let mut existant = chemin;
    let mut reste = Vec::new();
    while fs::symlink_metadata(existant).is_err() {
        match (existant.parent(), existant.file_name()) {
            (Some(parent), Some(nom)) => {
                reste.push(nom);
                existant = parent;
            }
            _ => break,
        }
    }
    let mut complet = fs::canonicalize(existant).unwrap_or_else(|_| existant.to_path_buf());
    for nom in reste.iter().rev() {
        complet.push(nom);
    }
    let forme = installation::chemin_comparable(&complet);
    match forme.strip_prefix(r"\\?\") {
        Some(reste) if reste.get(1..2) == Some(":") => reste.to_owned(),
        _ => forme,
    }
}

/// Les noms que le socle gère à la racine du dossier de données : jamais rangés.
const RESERVES: [&str; 7] = [
    FICHIER_REGLAGES,
    FICHIER_JOURNAL,
    FICHIER_RECENTS,
    DOSSIER_SAUVEGARDES,
    DOSSIER_CACHE,
    DOSSIER_SECRETS,
    DOSSIER_PROGRAMME,
];

impl Restes {
    /// Les restes sont-ils sûrs à ranger ? Un nom d'un seul élément, sans `..` ni séparateur, que le socle ne gère
    /// pas ; un chemin complet hors du dossier de données, qui ne le contient pas ; une entrée de démarrage qui n'est
    /// pas celle de l'appli.
    ///
    /// # Errors
    /// Le premier reste refusé, avec la raison.
    pub fn verifier(&self, dossier: &Dossier) -> Result<(), String> {
        for nom in &self.dans_le_dossier {
            verifier_nom(nom)?;
        }
        let racine = comparable(dossier.racine());
        for chemin in &self.ailleurs {
            if !chemin.is_absolute() || chemin.parent().is_none() {
                return Err(format!(
                    "« {} » : un chemin complet est attendu, hors d'une racine",
                    chemin.display()
                ));
            }
            let forme = comparable(chemin);
            if reprise::est_dans(&forme, &racine) || reprise::est_dans(&racine, &forme) {
                return Err(format!(
                    "« {} » : le dossier de données ne se range pas par ce chemin",
                    chemin.display()
                ));
            }
        }
        for nom in &self.demarrage {
            if nom.trim().is_empty() {
                return Err("une entrée de démarrage sans nom".to_owned());
            }
            if nom.eq_ignore_ascii_case(demarrage::nom_valeur()) {
                return Err(format!(
                    "« {nom} » est l'entrée de l'appli elle-même : l'exe installé la reprend"
                ));
            }
        }
        Ok(())
    }

    /// Les fichiers et dossiers déclarés, en chemins complets.
    fn chemins(&self, dossier: &Dossier) -> Vec<PathBuf> {
        self.dans_le_dossier
            .iter()
            .map(|nom| dossier.racine().join(nom))
            .chain(self.ailleurs.iter().cloned())
            .collect()
    }
}

fn verifier_nom(nom: &str) -> Result<(), String> {
    let refuse = |raison: &str| Err(format!("« {nom} » : {raison}"));
    if nom.trim().is_empty() || nom == "." || nom == ".." {
        return refuse("un nom de fichier ou de dossier est attendu");
    }
    if nom.contains(['\\', '/', ':']) {
        return refuse("un nom seul est attendu, sans chemin");
    }
    // Windows ignore un point ou une espace en fin de nom : « programme. » serait programme\.
    if nom.ends_with(['.', ' ']) {
        return refuse("un nom ne finit ni par un point ni par une espace");
    }
    if RESERVES.iter().any(|r| r.eq_ignore_ascii_case(nom)) {
        return refuse("le socle le gère, il ne se range pas");
    }
    Ok(())
}

/// La taille d'un fichier, ou d'un dossier et de tout ce qu'il contient ; les liens ne sont pas suivis, ce qui ne se
/// lit pas compte pour rien.
fn taille(chemin: &Path) -> u64 {
    let Ok(infos) = fs::symlink_metadata(chemin) else {
        return 0;
    };
    if infos.is_dir() {
        fs::read_dir(chemin)
            .map(|entrees| entrees.flatten().map(|e| taille(&e.path())).sum())
            .unwrap_or(0)
    } else {
        infos.len()
    }
}

/// Les exes de `processus` lancés depuis un des `chemins` (le fichier lui-même, ou un fichier rangé dedans).
fn lances_depuis(chemins: &[PathBuf], processus: &[PathBuf]) -> Vec<String> {
    let chemins: Vec<String> = chemins.iter().map(|c| comparable(c)).collect();
    processus
        .iter()
        .filter(|exe| {
            let exe = comparable(exe);
            chemins.iter().any(|c| reprise::est_dans(&exe, c))
        })
        .map(|exe| exe.display().to_string())
        .collect()
}

/// Ce qui reste de l'ancienne version, et ce qui empêcherait de le ranger.
pub fn apercu(dossier: &Dossier, restes: &Restes) -> Apercu {
    apercu_avec(dossier, restes, demarrage::CLE_RUN, &systeme::processus())
}

pub(crate) fn apercu_avec(
    dossier: &Dossier,
    restes: &Restes,
    cle_run: &str,
    processus: &[PathBuf],
) -> Apercu {
    let mut liste = Vec::new();
    for chemin in restes.chemins(dossier) {
        let Ok(infos) = fs::symlink_metadata(&chemin) else {
            continue;
        };
        liste.push(Reste {
            genre: if infos.is_dir() {
                Genre::Dossier
            } else {
                Genre::Fichier
            },
            chemin: chemin.display().to_string(),
            detail: String::new(),
            taille: taille(&chemin),
        });
    }
    for nom in &restes.demarrage {
        if let Some(commande) = systeme::lire_demarrage(cle_run, nom) {
            liste.push(Reste {
                genre: Genre::Demarrage,
                chemin: nom.clone(),
                detail: commande,
                taille: 0,
            });
        }
    }
    Apercu {
        reprise_faite: reprise::bilan(dossier).is_some(),
        en_cours: lances_depuis(&restes.chemins(dossier), processus),
        restes: liste,
        proposee: dossier.cache().join(TEMOIN_PROPOSEE).exists(),
        avertissement: None,
    }
}

/// Le dossier de rangement : `sauvegardes\ancienne-version-<date>\`, avec un numéro s'il existe déjà.
fn dossier_de_rangement(dossier: &Dossier) -> PathBuf {
    let base = format!("{PREFIXE}{}", crate::maintenant().unix_timestamp());
    let mut chemin = dossier.sauvegardes().join(&base);
    let mut numero = 2;
    while chemin.exists() {
        chemin = dossier.sauvegardes().join(format!("{base}-{numero}"));
        numero += 1;
    }
    chemin
}

/// « Le système ne peut pas déplacer le fichier vers un lecteur de disque différent » (`ERROR_NOT_SAME_DEVICE`).
const AUTRE_DISQUE: i32 = 17;

/// Le renommage a-t-il échoué parce que `vers` est sur un autre disque ?
fn est_un_autre_disque(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::CrossesDevices || e.raw_os_error() == Some(AUTRE_DISQUE)
}

/// Déplace `de` vers `vers` : un renommage, ou, seulement d'un disque à l'autre, une copie puis une suppression. Un
/// renommage refusé pour une autre raison (fichier ouvert, destination prise) ne supprime rien : le reste est dit
/// « non rangé » et reste entier.
fn deplacer(de: &Path, vers: &Path) -> io::Result<()> {
    if let Some(parent) = vers.parent() {
        fs::create_dir_all(parent)?;
    }
    match fs::rename(de, vers) {
        Err(e) if est_un_autre_disque(&e) => deplacer_en_copiant(de, vers),
        resultat => resultat,
    }
}

/// Le premier lien, jonction ou autre entrée qui n'est ni un fichier ni un dossier ordinaire sous `dossier`.
fn premier_special(dossier: &Path) -> io::Result<Option<PathBuf>> {
    for entree in fs::read_dir(dossier)? {
        let entree = entree?;
        let genre = entree.file_type()?;
        if genre.is_symlink() || !(genre.is_file() || genre.is_dir()) {
            return Ok(Some(entree.path()));
        }
        if genre.is_dir()
            && let Some(special) = premier_special(&entree.path())?
        {
            return Ok(Some(special));
        }
    }
    Ok(None)
}

/// Copie `de` dans `vers`, puis supprime `de`, pour un autre disque. La copie ne suit pas les liens : un reste qui en
/// contient un n'est pas déplacé du tout, plutôt que de supprimer ce qui n'a pas été copié. Rien n'est supprimé avant
/// que la copie soit complète, et une copie qui échoue ne laisse pas sa moitié.
fn deplacer_en_copiant(de: &Path, vers: &Path) -> io::Result<()> {
    let genre = fs::symlink_metadata(de)?;
    if genre.is_symlink() {
        return Err(io::Error::other(
            "c'est un lien : il ne se copie pas d'un disque à l'autre",
        ));
    }
    let existait = vers.exists();
    if genre.is_dir() {
        if let Some(special) = premier_special(de)? {
            return Err(io::Error::other(format!(
                "contient un lien ou une entrée spéciale ({}) : rien n'est déplacé",
                special.display()
            )));
        }
        if let Err(e) = reprise::copier_dossier(de, vers, &[]) {
            if !existait {
                let _ = fs::remove_dir_all(vers);
            }
            return Err(e);
        }
        fs::remove_dir_all(de).map_err(|e| {
            io::Error::other(format!(
                "copié dans {}, mais l'original n'a pas pu être retiré en entier : {e}",
                vers.display()
            ))
        })
    } else {
        if let Err(e) = fs::copy(de, vers) {
            if !existait {
                let _ = fs::remove_file(vers);
            }
            return Err(e);
        }
        fs::remove_file(de)
    }
}

/// Range les restes de l'ancienne version dans `sauvegardes\ancienne-version-<date>\` : les entrées de démarrage y
/// sont notées puis retirées, les fichiers et dossiers y sont déplacés. Un reste qui ne se range pas n'arrête pas
/// les autres : il est dit dans le bilan. Le bilan va au journal et dans le dossier de rangement.
///
/// # Errors
/// Les restes sont refusés ([`Restes::verifier`]), la reprise n'est pas faite, un processus tourne depuis un reste,
/// ou le dossier de rangement ne peut pas être écrit : rien n'est rangé.
pub fn ranger(dossier: &Dossier, restes: &Restes) -> Result<Rangement, String> {
    ranger_avec(dossier, restes, demarrage::CLE_RUN, &systeme::processus())
}

pub(crate) fn ranger_avec(
    dossier: &Dossier,
    restes: &Restes,
    cle_run: &str,
    processus: &[PathBuf],
) -> Result<Rangement, String> {
    restes.verifier(dossier)?;
    let apercu = apercu_avec(dossier, restes, cle_run, processus);
    if !apercu.reprise_faite {
        return Err("la reprise des données de l'ancienne version n'est pas encore faite".to_owned());
    }
    if !apercu.en_cours.is_empty() {
        return Err(format!(
            "l'ancienne version tourne encore ({}) : ferme-la d'abord",
            apercu.en_cours.join(", ")
        ));
    }
    if apercu.restes.is_empty() {
        return Ok(Rangement::default());
    }
    let cible = dossier_de_rangement(dossier);
    fs::create_dir_all(&cible).map_err(|e| format!("le dossier de rangement n'a pas pu être créé : {e}"))?;
    let mut bilan = Rangement {
        dossier: cible.display().to_string(),
        ..Rangement::default()
    };

    // Les entrées de démarrage d'abord : notées, puis retirées. Sans note écrite, aucune n'est retirée.
    let entrees: Vec<EntreeDemarrage> = apercu
        .restes
        .iter()
        .filter(|r| r.genre == Genre::Demarrage)
        .map(|r| EntreeDemarrage {
            nom: r.chemin.clone(),
            commande: r.detail.clone(),
        })
        .collect();
    if !entrees.is_empty() {
        let note = serde_json::to_string_pretty(&entrees).map_err(|e| e.to_string())?;
        crate::donnees::ecrire_entier(&cible.join(NOTE_DEMARRAGE), note.as_bytes())
            .map_err(|e| format!("les entrées de démarrage n'ont pas pu être notées : {e}"))?;
        for entree in &entrees {
            match systeme::retirer_demarrage(cle_run, &entree.nom) {
                Ok(()) => bilan.ranges.push(format!(
                    "démarrage avec Windows « {} » ({})",
                    entree.nom, entree.commande
                )),
                Err(e) => bilan
                    .non_ranges
                    .push(format!("démarrage avec Windows « {} » : {e}", entree.nom)),
            }
        }
    }

    for nom in &restes.dans_le_dossier {
        let de = dossier.racine().join(nom);
        if fs::symlink_metadata(&de).is_err() {
            continue;
        }
        noter_deplacement(&mut bilan, &de, &cible.join(nom));
    }
    for (rang, de) in restes.ailleurs.iter().enumerate() {
        if fs::symlink_metadata(de).is_err() {
            continue;
        }
        let nom = de
            .file_name()
            .map_or_else(|| "reste".to_owned(), |n| n.to_string_lossy().into_owned());
        noter_deplacement(
            &mut bilan,
            de,
            &cible.join("ailleurs").join(format!("{}-{nom}", rang + 1)),
        );
    }

    let note = serde_json::to_string_pretty(&bilan).map_err(|e| e.to_string())?;
    crate::donnees::ecrire_entier(&cible.join(NOTE), note.as_bytes()).map_err(|e| e.to_string())?;
    journal::consigner(
        dossier,
        "ancienne version",
        &format!(
            "{} reste(s) rangé(s), {} non rangé(s), dans {}",
            bilan.ranges.len(),
            bilan.non_ranges.len(),
            bilan.dossier
        ),
    );
    for ligne in &bilan.non_ranges {
        journal::consigner(dossier, "ancienne version", &format!("non rangé : {ligne}"));
    }
    Ok(bilan)
}

fn noter_deplacement(bilan: &mut Rangement, de: &Path, vers: &Path) {
    match deplacer(de, vers) {
        Ok(()) => bilan.ranges.push(de.display().to_string()),
        Err(e) => bilan.non_ranges.push(format!("{} : {e}", de.display())),
    }
}

/// Le registre et la liste des processus, sous Windows.
#[cfg(windows)]
pub mod windows {
    use std::io;
    use std::path::PathBuf;

    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};

    use crate::demarrage::CLE_APPROUVES;

    /// La commande de l'entrée `nom` sous la clé `cle_run` de HKCU ; rien si elle n'existe pas.
    pub fn lire_demarrage(cle_run: &str, nom: &str) -> Option<String> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(cle_run)
            .ok()
            .and_then(|cle| cle.get_value::<String, _>(nom).ok())
    }

    /// Retire l'entrée `nom` sous `cle_run`, et la note que Windows a pu poser dans `StartupApproved`.
    ///
    /// # Errors
    /// L'erreur du registre ; une entrée déjà absente n'en est pas une.
    pub fn retirer_demarrage(cle_run: &str, nom: &str) -> io::Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let retirer = |cle: &str| match hkcu.open_subkey_with_flags(cle, KEY_SET_VALUE) {
            Ok(cle) => match cle.delete_value(nom) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        };
        let run = retirer(cle_run);
        // La note de « Applications de démarrage » n'existe que sous la vraie clé `Run`.
        let approuves = if cle_run == crate::demarrage::CLE_RUN {
            retirer(CLE_APPROUVES)
        } else {
            Ok(())
        };
        run.and(approuves)
    }

    /// Les exes des processus qui tournent sous ce compte et dont Windows donne le chemin, sauf celui-ci.
    #[allow(unsafe_code)]
    pub fn processus() -> Vec<PathBuf> {
        use ::windows::Win32::Foundation::CloseHandle;
        use ::windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
        };
        use ::windows::Win32::System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        };
        use ::windows::core::PWSTR;

        let moi = std::process::id();
        let mut exes = Vec::new();
        // SAFETY : l'instantané et chaque handle de processus ne servent que dans ce bloc, puis sont fermés ;
        // `entree` et `tampon` sont des variables locales de la bonne taille, dont la taille est donnée à Windows.
        unsafe {
            let Ok(instantane) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return exes;
            };
            let mut entree = PROCESSENTRY32W {
                dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).unwrap_or(0),
                ..PROCESSENTRY32W::default()
            };
            let mut suite = Process32FirstW(instantane, &raw mut entree).is_ok();
            while suite {
                let pid = entree.th32ProcessID;
                if pid != moi
                    && let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                {
                    let mut tampon = [0u16; 1024];
                    let mut longueur = u32::try_from(tampon.len()).unwrap_or(0);
                    if QueryFullProcessImageNameW(
                        handle,
                        PROCESS_NAME_WIN32,
                        PWSTR(tampon.as_mut_ptr()),
                        &raw mut longueur,
                    )
                    .is_ok()
                        && let Some(chemin) = tampon.get(..longueur as usize)
                    {
                        exes.push(PathBuf::from(String::from_utf16_lossy(chemin)));
                    }
                    let _ = CloseHandle(handle);
                }
                suite = Process32NextW(instantane, &raw mut entree).is_ok();
            }
            let _ = CloseHandle(instantane);
        }
        exes
    }
}

#[cfg(windows)]
use self::windows as systeme;

/// Hors de Windows (tests) : ni registre ni processus.
#[cfg(not(windows))]
mod systeme {
    use std::io;
    use std::path::PathBuf;

    pub fn lire_demarrage(_cle_run: &str, _nom: &str) -> Option<String> {
        None
    }

    pub fn retirer_demarrage(_cle_run: &str, _nom: &str) -> io::Result<()> {
        Ok(())
    }

    pub fn processus() -> Vec<PathBuf> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La copie de repli (autre disque) ne supprime jamais ce qu'elle n'a pas copié : un lien dans le reste fait tout
    /// refuser.
    #[test]
    fn la_copie_de_repli_refuse_un_reste_qui_contient_un_lien() {
        let temp = tempfile::tempdir().unwrap();
        let de = temp.path().join("reste");
        let cible = temp.path().join("cible");
        fs::create_dir_all(&de).unwrap();
        fs::create_dir_all(&cible).unwrap();
        fs::write(de.join("a.txt"), "a").unwrap();
        fs::write(cible.join("b.txt"), "b").unwrap();
        let lien = de.join("lien");
        let sortie = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&lien)
            .arg(&cible)
            .output()
            .unwrap();
        assert!(sortie.status.success(), "{sortie:?}");
        let vers = temp.path().join("rangement");
        assert!(deplacer_en_copiant(&de, &vers).is_err());
        assert!(de.join("a.txt").is_file(), "le reste est encore entier");
        assert!(
            cible.join("b.txt").is_file(),
            "la cible du lien n'est pas touchée"
        );
        assert!(!vers.exists(), "rien n'est copié");
        // Retire la jonction seule, jamais sa cible.
        fs::remove_dir(&lien).unwrap();
    }

    #[test]
    fn la_copie_de_repli_deplace_un_dossier_ordinaire() {
        let temp = tempfile::tempdir().unwrap();
        let de = temp.path().join("reste");
        fs::create_dir_all(de.join("dedans")).unwrap();
        fs::write(de.join("a.txt"), "a").unwrap();
        fs::write(de.join("dedans").join("b.txt"), "b").unwrap();
        let vers = temp.path().join("rangement");
        deplacer_en_copiant(&de, &vers).unwrap();
        assert!(!de.exists());
        assert_eq!(fs::read_to_string(vers.join("a.txt")).unwrap(), "a");
        assert_eq!(
            fs::read_to_string(vers.join("dedans").join("b.txt")).unwrap(),
            "b"
        );
    }

    #[test]
    fn une_copie_qui_echoue_laisse_le_reste_entier() {
        let temp = tempfile::tempdir().unwrap();
        let de = temp.path().join("reste");
        fs::create_dir_all(&de).unwrap();
        fs::write(de.join("a.txt"), "a").unwrap();
        // Un fichier à la place du dossier de destination : la copie ne peut pas commencer.
        let vers = temp.path().join("rangement");
        fs::write(&vers, "un fichier").unwrap();
        assert!(deplacer_en_copiant(&de, &vers).is_err());
        assert!(de.join("a.txt").is_file());
        assert_eq!(
            fs::read_to_string(&vers).unwrap(),
            "un fichier",
            "la destination n'est pas touchée"
        );
    }

    /// Le vrai cas : un reste sur un autre disque que le dossier de rangement. Il faut un second lecteur : à lancer à la
    /// main (`cargo test --all-features rangement_d_un_disque_a_l_autre -- --ignored`).
    #[test]
    #[ignore = "demande un second disque (D:\\) sur le poste"]
    fn rangement_d_un_disque_a_l_autre() {
        assert!(Path::new("D:\\").exists(), "pas de second disque D:\\");
        let ici = tempfile::tempdir().unwrap();
        let la = tempfile::tempdir_in("D:\\").unwrap();
        let de = la.path().join("reste");
        fs::create_dir_all(de.join("dedans")).unwrap();
        fs::write(de.join("dedans").join("a.txt"), "a").unwrap();
        fs::create_dir_all(ici.path().join("rangement")).unwrap();
        let vers = ici.path().join("rangement").join("reste");
        // Le renommage seul échoue bien pour cette raison.
        let refus = fs::rename(&de, vers.with_file_name("essai")).unwrap_err();
        assert!(est_un_autre_disque(&refus), "{refus:?}");
        deplacer(&de, &vers).unwrap();
        assert!(!de.exists());
        assert_eq!(
            fs::read_to_string(vers.join("dedans").join("a.txt")).unwrap(),
            "a"
        );
    }

    #[test]
    fn seul_un_changement_de_disque_est_reconnu() {
        assert!(est_un_autre_disque(&io::Error::from_raw_os_error(AUTRE_DISQUE)));
        // « Accès refusé » et « fichier utilisé par un autre processus » ne le sont pas.
        assert!(!est_un_autre_disque(&io::Error::from_raw_os_error(5)));
        assert!(!est_un_autre_disque(&io::Error::from_raw_os_error(32)));
    }

    /// Un renommage refusé pour une autre raison qu'un changement de disque (fichier ouvert, destination prise) ne
    /// doit rien supprimer : le reste est dit « non rangé », et il est encore là, entier.
    #[test]
    fn un_renommage_refuse_ne_supprime_rien() {
        let temp = tempfile::tempdir().unwrap();
        let de = temp.path().join("reste");
        fs::create_dir_all(de.join("dedans")).unwrap();
        fs::write(de.join("dedans").join("a.txt"), "a").unwrap();
        let vers = temp.path().join("rangement");
        fs::create_dir_all(&vers).unwrap();
        fs::write(vers.join("deja.txt"), "d").unwrap();
        assert!(deplacer(&de, &vers).is_err());
        assert!(
            de.join("dedans").join("a.txt").is_file(),
            "le reste est encore entier"
        );
        assert!(vers.join("deja.txt").is_file());
    }

    fn dossier_repris() -> (tempfile::TempDir, Dossier) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        let racine = dossier.racine().to_path_buf();
        reprise::une_fois(&dossier, &racine, |_, _, _| {}).unwrap();
        (temp, dossier)
    }

    fn restes_de(dossier: &Dossier, ailleurs: &Path) -> Restes {
        fs::write(dossier.racine().join("Aria-Essai.exe"), b"ancien exe").unwrap();
        fs::write(dossier.racine().join("config.json"), "{}").unwrap();
        fs::create_dir_all(dossier.racine().join("certificats").join("acme")).unwrap();
        fs::write(
            dossier.racine().join("certificats").join("acme").join("c.key"),
            "pem",
        )
        .unwrap();
        fs::create_dir_all(ailleurs).unwrap();
        fs::write(ailleurs.join("instance.json"), "{}").unwrap();
        Restes {
            dans_le_dossier: vec![
                "Aria-Essai.exe".to_owned(),
                "config.json".to_owned(),
                "certificats".to_owned(),
                "absent.txt".to_owned(),
            ],
            ailleurs: vec![ailleurs.to_path_buf()],
            demarrage: Vec::new(),
        }
    }

    #[test]
    fn un_nom_qui_sort_du_dossier_ou_que_le_socle_gere_est_refuse() {
        let (_t, dossier) = dossier_repris();
        for nom in [
            "",
            "..",
            r"..\x",
            "a/b",
            "C:x",
            "programme.",
            "Reglages.json",
            "secrets",
            "SAUVEGARDES",
        ] {
            let restes = Restes {
                dans_le_dossier: vec![nom.to_owned()],
                ..Restes::default()
            };
            assert!(
                restes.verifier(&dossier).is_err(),
                "{nom:?} aurait dû être refusé"
            );
        }
        let bon = Restes {
            dans_le_dossier: vec!["config.json".to_owned(), "Aria-Essai.exe".to_owned()],
            ..Restes::default()
        };
        assert!(bon.verifier(&dossier).is_ok());
    }

    #[test]
    fn un_chemin_ailleurs_ne_touche_pas_au_dossier_de_donnees() {
        let (temp, dossier) = dossier_repris();
        let refuses = [
            PathBuf::from("relatif"),
            dossier.racine().to_path_buf(),
            dossier.racine().join("data"),
            temp.path().to_path_buf(),
        ];
        for chemin in refuses {
            let restes = Restes {
                ailleurs: vec![chemin.clone()],
                ..Restes::default()
            };
            assert!(
                restes.verifier(&dossier).is_err(),
                "{} aurait dû être refusé",
                chemin.display()
            );
        }
        let racine_du_disque = dossier.racine().ancestors().last().unwrap().to_path_buf();
        let restes = Restes {
            ailleurs: vec![racine_du_disque],
            ..Restes::default()
        };
        assert!(restes.verifier(&dossier).is_err());
    }

    #[test]
    fn l_entree_de_demarrage_de_l_appli_elle_meme_est_refusee() {
        let (_t, dossier) = dossier_repris();
        let restes = Restes {
            demarrage: vec![demarrage::nom_valeur().to_lowercase()],
            ..Restes::default()
        };
        assert!(restes.verifier(&dossier).is_err());
        let restes = Restes {
            demarrage: vec!["AriaEssaiAncien".to_owned()],
            ..Restes::default()
        };
        assert!(restes.verifier(&dossier).is_ok());
    }

    #[test]
    fn l_apercu_liste_ce_qui_reste_avec_sa_taille() {
        let (temp, dossier) = dossier_repris();
        let restes = restes_de(&dossier, &temp.path().join("AriaEssai"));
        let apercu = apercu_avec(&dossier, &restes, r"Software\Aria-Essais-sans-cle", &[]);
        assert!(apercu.reprise_faite);
        assert!(apercu.en_cours.is_empty());
        let resume: Vec<(Genre, u64)> = apercu.restes.iter().map(|r| (r.genre, r.taille)).collect();
        assert_eq!(
            resume,
            vec![
                (Genre::Fichier, 10),
                (Genre::Fichier, 2),
                (Genre::Dossier, 3),
                (Genre::Dossier, 2),
            ]
        );
    }

    #[test]
    fn le_rangement_n_est_propose_qu_une_fois() {
        let (temp, dossier) = dossier_repris();
        let restes = restes_de(&dossier, &temp.path().join("AriaEssai"));
        let avant = apercu_avec(&dossier, &restes, r"Software\Aria-Essais-sans-cle", &[]);
        assert!(!avant.proposee);
        noter_proposee(&dossier).unwrap();
        let apres = apercu_avec(&dossier, &restes, r"Software\Aria-Essais-sans-cle", &[]);
        assert!(apres.proposee);
        // Le témoin ne fait pas partie des restes, et ne change rien à ce qui se range.
        assert_eq!(apres.restes, avant.restes);
    }

    #[test]
    fn un_processus_lance_depuis_un_reste_est_vu() {
        let (temp, dossier) = dossier_repris();
        let ailleurs = temp.path().join("AriaEssai");
        let restes = restes_de(&dossier, &ailleurs);
        let processus = vec![
            dossier.racine().join("ARIA-ESSAI.EXE"),
            ailleurs.join("moteur").join("serveur.exe"),
            dossier.programme().join("Aria-Essai.exe"),
            temp.path().join("AriaEssaiAutre").join("x.exe"),
        ];
        let apercu = apercu_avec(&dossier, &restes, r"Software\Aria-Essais-sans-cle", &processus);
        assert_eq!(apercu.en_cours.len(), 2);
        let refus = ranger_avec(&dossier, &restes, r"Software\Aria-Essais-sans-cle", &processus).unwrap_err();
        assert!(refus.contains("tourne encore"), "{refus}");
        assert!(
            dossier.racine().join("Aria-Essai.exe").is_file(),
            "rien n'est rangé"
        );
    }

    #[test]
    fn rien_ne_se_range_avant_la_reprise() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        let restes = restes_de(&dossier, &temp.path().join("AriaEssai"));
        let refus = ranger_avec(&dossier, &restes, r"Software\Aria-Essais-sans-cle", &[]).unwrap_err();
        assert!(refus.contains("reprise"), "{refus}");
        assert!(dossier.racine().join("config.json").is_file());
    }

    #[test]
    fn ranger_deplace_tout_dans_les_sauvegardes_sans_rien_supprimer() {
        let (temp, dossier) = dossier_repris();
        let ailleurs = temp.path().join("AriaEssai");
        let restes = restes_de(&dossier, &ailleurs);
        let bilan = ranger_avec(&dossier, &restes, r"Software\Aria-Essais-sans-cle", &[]).unwrap();
        assert!(bilan.non_ranges.is_empty(), "{:?}", bilan.non_ranges);
        assert_eq!(bilan.ranges.len(), 4);
        let cible = PathBuf::from(&bilan.dossier);
        assert!(cible.starts_with(dossier.sauvegardes()));
        assert!(cible.file_name().unwrap().to_string_lossy().starts_with(PREFIXE));
        // Plus rien à l'ancienne place…
        assert!(!dossier.racine().join("Aria-Essai.exe").exists());
        assert!(!dossier.racine().join("certificats").exists());
        assert!(!ailleurs.exists());
        // … et tout dans le dossier de rangement, contenu compris.
        assert_eq!(fs::read(cible.join("Aria-Essai.exe")).unwrap(), b"ancien exe");
        assert_eq!(
            fs::read_to_string(cible.join("certificats").join("acme").join("c.key")).unwrap(),
            "pem"
        );
        assert!(
            cible
                .join("ailleurs")
                .join("1-AriaEssai")
                .join("instance.json")
                .is_file()
        );
        // Ce que le socle gère n'a pas bougé.
        assert!(dossier.sauvegardes().join(reprise::TEMOIN).is_file());
        // Le bilan est noté dans le dossier de rangement et au journal.
        let note: Rangement = serde_json::from_str(&fs::read_to_string(cible.join(NOTE)).unwrap()).unwrap();
        assert_eq!(note, bilan);
        assert!(
            journal::lire(&dossier)
                .iter()
                .any(|o| o.genre == "ancienne version")
        );
        // Une seconde fois : plus rien à ranger, aucun dossier créé, rien de touché.
        let encore = ranger_avec(&dossier, &restes, r"Software\Aria-Essais-sans-cle", &[]).unwrap();
        assert_eq!(encore, Rangement::default());
        assert!(cible.join("Aria-Essai.exe").is_file());
    }

    #[cfg(windows)]
    mod registre {
        use super::*;
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        /// Une clé à part sous HKCU, jamais celle que lit Windows ; effacée à la fin du test.
        struct CleDeTest(String);

        impl Drop for CleDeTest {
            fn drop(&mut self) {
                let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.0);
            }
        }

        #[test]
        fn l_entree_de_demarrage_est_notee_puis_retiree() {
            let cle = CleDeTest(format!(r"Software\Aria-Essais-{}-ancienne", std::process::id()));
            let (run, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(&cle.0).unwrap();
            let commande = r#""C:\Ancien\AriaEssai.exe" -tray"#;
            run.set_value("AriaEssaiAncien", &commande).unwrap();
            run.set_value("AutreProgramme", &"autre.exe").unwrap();

            let (_t, dossier) = dossier_repris();
            let restes = Restes {
                demarrage: vec!["AriaEssaiAncien".to_owned()],
                ..Restes::default()
            };
            let apercu = apercu_avec(&dossier, &restes, &cle.0, &[]);
            assert_eq!(apercu.restes.len(), 1);
            assert_eq!(apercu.restes[0].genre, Genre::Demarrage);
            assert_eq!(apercu.restes[0].detail, commande);

            let bilan = ranger_avec(&dossier, &restes, &cle.0, &[]).unwrap();
            assert_eq!(bilan.ranges.len(), 1, "{bilan:?}");
            assert!(run.get_raw_value("AriaEssaiAncien").is_err());
            assert!(
                run.get_raw_value("AutreProgramme").is_ok(),
                "seule l'entrée déclarée part"
            );
            let notees: Vec<EntreeDemarrage> = serde_json::from_str(
                &fs::read_to_string(PathBuf::from(&bilan.dossier).join(NOTE_DEMARRAGE)).unwrap(),
            )
            .unwrap();
            assert_eq!(
                notees,
                vec![EntreeDemarrage {
                    nom: "AriaEssaiAncien".to_owned(),
                    commande: commande.to_owned()
                }]
            );
        }

        #[test]
        fn un_vrai_processus_lance_depuis_un_reste_bloque_le_rangement() {
            let (temp, dossier) = dossier_repris();
            let ailleurs = temp.path().join("AriaEssai");
            let restes = restes_de(&dossier, &ailleurs);
            // Une copie de ping.exe dans le reste « ailleurs », qui tourne quelques secondes.
            let systeme = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32");
            let exe = ailleurs.join("ping.exe");
            fs::copy(systeme.join("ping.exe"), &exe).unwrap();
            let mut enfant = std::process::Command::new(&exe)
                .args(["-n", "30", "127.0.0.1"])
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap();
            let processus = super::super::windows::processus();
            let refus = ranger_avec(&dossier, &restes, r"Software\Aria-Essais-sans-cle", &processus);
            let _ = enfant.kill();
            let _ = enfant.wait();
            let refus = refus.unwrap_err();
            assert!(refus.contains("ping.exe"), "{refus}");
            assert!(ailleurs.join("instance.json").is_file(), "rien n'est rangé");
        }

        #[test]
        fn la_liste_des_processus_voit_d_autres_exes() {
            let exes = super::super::windows::processus();
            // Au moins l'Explorateur ou un service du compte : la liste n'est pas vide, et ce sont des exes.
            assert!(!exes.is_empty());
            assert!(exes.iter().all(|e| e.is_absolute()));
        }
    }
}
