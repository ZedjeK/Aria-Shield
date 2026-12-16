//! Installation par l'exe lui-même : lancé depuis le zip décompressé, il propose de se ranger dans `programme\` du
//! dossier de données avec tout ce que liste `fichiers.txt`, en gardant la version qui s'y trouvait. Ce n'est pas
//! un installeur : rien n'est écrit hors du dossier de données, sauf le raccourci demandé, et l'exe reste
//! utilisable là où il est (« Lancer sans installer »).
//!
//! Les copies ne reprennent que le contenu des fichiers : la marque « téléchargé d'Internet » (flux
//! `Zone.Identifier`) reste sur le zip et ne suit pas l'appli installée.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use crate::mises_a_jour::lire_actuelle;
use crate::{Dossier, identite};

/// Le fichier qui liste ce que livre une version, un nom par ligne (écrit par `tools\empaqueter.ps1`).
pub const LISTE: &str = "fichiers.txt";

/// Le fichier qui dit d'où vient le zip ; sa première ligne finit par le numéro de version.
pub const INFOS_BUILD: &str = "BUILDINFO.txt";

/// Le dossier des versions gardées, dans les sauvegardes.
pub const DOSSIER_VERSIONS: &str = "versions";

pub(crate) const SUFFIXE_NOUVEAU: &str = ".nouveau";
pub(crate) const SUFFIXE_ANCIEN: &str = ".ancien";
const SUFFIXE_TEMPORAIRE: &str = ".tmp";

/// Le nom de l'exe livré, sous lequel il est installé.
pub fn nom_exe() -> String {
    format!("{}.exe", identite::nom_exe())
}

/// Où tourne l'exe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Dans `programme\` : installée.
    Installee,
    /// Téléchargements, Bureau, clé USB… : l'exe peut s'installer.
    Ailleurs,
}

/// Un chemin sous une forme qui se compare : canonisé s'il existe, sans séparateur final, en minuscules (Windows
/// ignore la casse).
pub(crate) fn chemin_comparable(p: &Path) -> String {
    let complet = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    complet
        .to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_lowercase()
}

/// Les deux dossiers sont-ils le même ? Sans tenir compte de la casse, comme Windows.
pub(crate) fn meme_dossier(a: &Path, b: &Path) -> bool {
    chemin_comparable(a) == chemin_comparable(b)
}

/// Où tourne cet exe, par rapport à `programme\`.
pub fn place_de(exe: &Path, programme: &Path) -> Place {
    match exe.parent() {
        Some(dossier) if meme_dossier(dossier, programme) => Place::Installee,
        _ => Place::Ailleurs,
    }
}

/// La liste des fichiers livrés, lue à côté de l'exe ; rien si elle manque ou ne convient pas (un nom qui sortirait
/// du dossier, ou pas d'exe de l'appli dedans).
///
/// # Errors
/// Une lecture qui échoue.
pub fn lire_liste(dossier: &Path) -> io::Result<Option<Vec<String>>> {
    let chemin = dossier.join(LISTE);
    let texte = match fs::read_to_string(&chemin) {
        Ok(texte) => texte,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let noms: Vec<String> = texte
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    let simple = |n: &String| {
        Path::new(n).file_name().is_some_and(|f| f == n.as_str())
            && !n.contains(['\\', '/', ':'])
            && !n.eq_ignore_ascii_case(LISTE)
    };
    let exe = nom_exe();
    if noms.is_empty() || !noms.iter().all(simple) || !noms.iter().any(|n| n.eq_ignore_ascii_case(&exe)) {
        return Ok(None);
    }
    Ok(Some(noms))
}

/// Les noms de la liste absents du dossier.
pub fn manquants<'a>(dossier: &Path, noms: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    noms.into_iter()
        .filter(|n| !dossier.join(n).is_file())
        .cloned()
        .collect()
}

/// Copie le contenu seul (sans flux de données secondaire, donc sans la marque « téléchargé d'Internet ») et
/// garde la date de modification.
///
/// # Errors
/// Une lecture ou une écriture qui échoue.
pub fn copier_contenu(de: &Path, vers: &Path) -> io::Result<()> {
    let mut entree = File::open(de)?;
    let mut sortie = File::create(vers)?;
    io::copy(&mut entree, &mut sortie)?;
    if let Ok(date) = entree.metadata().and_then(|m| m.modified()) {
        sortie.set_modified(date)?;
    }
    sortie.sync_all()
}

/// Ce que fait un lancement, selon d'où vient l'exe (décision 0008).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lancement {
    /// L'exe tourne depuis `programme\` : l'appli s'ouvre.
    Installee,
    /// Zip décompressé en entier, hors de `programme\` : l'exe propose de s'installer, et l'appli se ferme s'il est
    /// refusé.
    AInstaller,
    /// Lancé depuis l'aperçu du zip de l'Explorateur (ou un zip décompressé à moitié) : l'exe demande de
    /// décompresser d'abord, et s'arrête.
    ADecompresser,
    /// Un exe compilé à la main (sans `fichiers.txt`, hors du dossier temporaire) : il s'ouvre sur place.
    Developpement,
}

/// Un dossier temporaire où l'Explorateur extrait un fichier ouvert dans l'aperçu d'un zip
/// (`%TEMP%\Temp1_Aria-Nom-1.0.0.zip\…`) ? Le nom du dossier dit d'où il vient.
fn dossier_d_apercu(chemin: &Path) -> bool {
    chemin.components().any(|partie| {
        let nom = partie.as_os_str().to_string_lossy().to_lowercase();
        nom.strip_prefix("temp")
            .and_then(|reste| reste.split_once('_'))
            .is_some_and(|(numero, zip)| {
                !numero.is_empty() && numero.bytes().all(|c| c.is_ascii_digit()) && zip.ends_with(".zip")
            })
    })
}

/// Ce que fait ce lancement de `exe`, `temporaire` étant le dossier temporaire de l'utilisateur.
pub fn lancement(exe: &Path, dossier: &Dossier, temporaire: Option<&Path>) -> Lancement {
    if place_de(exe, &dossier.programme()) == Place::Installee {
        return Lancement::Installee;
    }
    let Some(dossier_exe) = exe.parent() else {
        return Lancement::Developpement;
    };
    let liste = lire_liste(dossier_exe).ok().flatten();
    let complet = liste
        .as_ref()
        .is_some_and(|noms| manquants(dossier_exe, noms).is_empty());
    let dans_le_temporaire = temporaire.is_some_and(|t| dossier_exe.starts_with(t));
    if dossier_d_apercu(dossier_exe) || (dans_le_temporaire && !complet) {
        return Lancement::ADecompresser;
    }
    match liste {
        Some(_) if complet => Lancement::AInstaller,
        // La liste est là mais des fichiers manquent : un zip décompressé à moitié.
        Some(_) => Lancement::ADecompresser,
        None => Lancement::Developpement,
    }
}

/// La version installée dans `programme\`, lue dans son `BUILDINFO.txt` ; rien s'il n'y a pas d'appli installée.
pub fn version_installee(programme: &Path) -> Option<String> {
    if !programme.join(nom_exe()).is_file() {
        return None;
    }
    let infos = fs::read_to_string(programme.join(INFOS_BUILD)).ok();
    let version = infos
        .as_deref()
        .and_then(|t| t.lines().next())
        .and_then(|l| l.split_whitespace().last())
        .filter(|v| lire_actuelle(v).is_some());
    Some(version.unwrap_or("precedente").to_owned())
}

/// Les dossiers que touche l'installation.
#[derive(Debug, Clone)]
pub struct Chemins {
    /// `programme\`.
    pub programme: PathBuf,
    /// `sauvegardes\versions\`.
    pub versions: PathBuf,
    /// `cache\installation\` : dossier de travail, vidé à la fin.
    pub travail: PathBuf,
}

impl Chemins {
    /// Ceux du dossier de données.
    pub fn du_dossier(dossier: &Dossier) -> Self {
        Self {
            programme: dossier.programme(),
            versions: dossier.versions(),
            travail: dossier.travail_installation(),
        }
    }

    /// Où ira une ancienne version que le socle n'a pas installée ([`a_mettre_de_cote`]). Jamais pour une appli élevée
    /// en permanence : son dossier de `Program Files` contient aussi le dossier de travail, le cache d'affichage et les
    /// versions gardées, qui partiraient avec.
    pub fn a_mettre_de_cote(&self) -> Option<PathBuf> {
        if self.travail.starts_with(&self.programme) {
            return None;
        }
        a_mettre_de_cote(&self.programme)
    }
}

/// Une installation refusée ou ratée : rien n'a changé, le message dit pourquoi.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Echec(pub String);

/// Le suffixe du dossier où part une version que le socle n'a pas installée.
const SUFFIXE_PRECEDENT: &str = ".precedent";

/// `programme\` contient une version que le socle n'a pas installée (sans `fichiers.txt` : l'ancienne version d'une
/// refonte, en Python par exemple) : où elle sera mise de côté, entière, avant d'installer. `programme.precedent\`,
/// ou `-2`, `-3`… : rien n'est remplacé ni supprimé. `None` s'il n'y a rien à mettre de côté.
pub fn a_mettre_de_cote(programme: &Path) -> Option<PathBuf> {
    if programme.join(LISTE).is_file() || fs::read_dir(programme).ok()?.next().is_none() {
        return None;
    }
    let base = suffixe(programme, SUFFIXE_PRECEDENT);
    std::iter::once(base.clone())
        .chain((2..100).map(|n| suffixe(&base, &format!("-{n}"))))
        .find(|p| !p.exists())
}

/// Après un échec : `programme\` neuf s'en va, l'ancienne version reprend sa place.
fn remettre(programme: &Path, de_cote: &Path) {
    supprimer_dossier(programme);
    let _ = fs::rename(de_cote, programme);
}

const DECOMPRESSER: &str = "Décompresse d'abord le zip en entier (clic droit, « Extraire tout »).";

/// Range dans `programme\` l'exe et tout ce que liste son `fichiers.txt`, en gardant la version qui s'y trouvait,
/// et renvoie le chemin de l'exe installé, à relancer. À la moindre erreur, rien n'a changé.
///
/// # Errors
/// [`Echec`], avec la raison en français.
pub fn installer(exe: &Path, chemins: &Chemins) -> Result<PathBuf, Echec> {
    let source = fs::canonicalize(exe).map_err(|_| Echec("L'exe de l'appli est introuvable.".to_owned()))?;
    let dossier_source = source
        .parent()
        .ok_or_else(|| Echec("Le dossier de l'exe est introuvable.".to_owned()))?;
    let noms = lire_liste(dossier_source)
        .map_err(|e| Echec(format!("La liste des fichiers n'a pas pu être lue : {e}")))?
        .ok_or_else(|| Echec(format!("{LISTE} manque à côté de l'exe. {DECOMPRESSER}")))?;
    let exe_livre = nom_exe();
    // L'exe en cours peut porter un autre nom (« Aria-X (1).exe ») : il est copié sous le bon.
    let absents = manquants(
        dossier_source,
        noms.iter().filter(|n| !n.eq_ignore_ascii_case(&exe_livre)),
    );
    if !absents.is_empty() {
        return Err(Echec(format!(
            "Il manque à côté de l'exe : {}. {DECOMPRESSER}",
            absents.join(", ")
        )));
    }

    let resultat = preparer_et_echanger(&source, dossier_source, &noms, chemins);
    supprimer_dossier(&chemins.travail);
    resultat?;
    Ok(chemins.programme.join(exe_livre))
}

fn preparer_et_echanger(
    source: &Path,
    dossier_source: &Path,
    noms: &[String],
    chemins: &Chemins,
) -> Result<(), Echec> {
    let copie = |e: io::Error| Echec(format!("Les fichiers n'ont pas pu être copiés : {e}"));
    supprimer_dossier(&chemins.travail);
    fs::create_dir_all(&chemins.travail).map_err(copie)?;
    let exe_livre = nom_exe();
    for nom in noms {
        let de = if nom.eq_ignore_ascii_case(&exe_livre) {
            source.to_path_buf()
        } else {
            dossier_source.join(nom)
        };
        copier_contenu(&de, &chemins.travail.join(nom)).map_err(copie)?;
    }
    copier_contenu(&dossier_source.join(LISTE), &chemins.travail.join(LISTE)).map_err(copie)?;
    let de_cote = chemins.a_mettre_de_cote();
    if let Some(de_cote) = &de_cote {
        fs::rename(&chemins.programme, de_cote).map_err(|e| {
            Echec(format!(
                "L'ancienne version n'a pas pu être mise de côté ({e}). Ferme-la (menu de son icône, « Quitter »), puis \
                 réessaie."
            ))
        })?;
    }
    let resultat = poser(chemins, noms);
    if resultat.is_err()
        && let Some(de_cote) = &de_cote
    {
        remettre(&chemins.programme, de_cote);
    }
    resultat
}

/// Garde la version installée, puis pose les fichiers préparés dans `programme\`.
fn poser(chemins: &Chemins, noms: &[String]) -> Result<(), Echec> {
    fs::create_dir_all(&chemins.programme)
        .map_err(|e| Echec(format!("Les fichiers n'ont pas pu être copiés : {e}")))?;
    if let Some(version) = version_installee(&chemins.programme) {
        garder(&chemins.programme, &version, &chemins.versions)
            .map_err(|e| Echec(format!("La version installée n'a pas pu être mise de côté : {e}")))?;
    }
    let mut tous = noms.to_vec();
    tous.push(LISTE.to_owned());
    echanger(&chemins.travail, &chemins.programme, &tous)
}

/// Copie la version installée dans `versions`, sous son numéro, et retire les versions gardées avant elle. La copie
/// se fait à côté, puis prend sa place : une copie interrompue ne remplace jamais une version déjà gardée.
///
/// # Errors
/// Une copie qui échoue, ou pas d'exe dans `programme`.
pub fn garder(programme: &Path, version: &str, versions: &Path) -> io::Result<()> {
    let noms = lire_liste(programme)
        .ok()
        .flatten()
        .unwrap_or_else(|| vec![nom_exe()]);
    let temporaire = versions.join(format!("{version}{SUFFIXE_TEMPORAIRE}"));
    supprimer_dossier(&temporaire);
    fs::create_dir_all(&temporaire)?;
    for nom in noms.iter().map(String::as_str).chain([LISTE]) {
        let de = programme.join(nom);
        if de.is_file() {
            copier_contenu(&de, &temporaire.join(nom))?;
        }
    }
    if !temporaire.join(nom_exe()).is_file() {
        supprimer_dossier(&temporaire);
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} introuvable dans « {} »", nom_exe(), programme.display()),
        ));
    }
    for entree in fs::read_dir(versions)? {
        let autre = entree?.path();
        if autre.is_dir() && autre != temporaire {
            fs::remove_dir_all(&autre)?;
        }
    }
    fs::rename(&temporaire, versions.join(version))
}

/// Remplace, dans `cible`, chaque fichier de la liste par celui de `source`. Le fichier en place est renommé en
/// « .ancien » (un exe qui tourne se renomme, il ne s'écrase pas). À la première erreur, tout est défait.
///
/// # Errors
/// [`Echec`] : rien n'a été changé.
pub fn echanger(source: &Path, cible: &Path, noms: &[String]) -> Result<(), Echec> {
    let mut faits: Vec<(PathBuf, bool)> = Vec::new();
    for nom in noms {
        let de = source.join(nom);
        if !de.is_file() {
            continue;
        }
        let place = cible.join(nom);
        let nouveau = suffixe(&place, SUFFIXE_NOUVEAU);
        let ancien = suffixe(&place, SUFFIXE_ANCIEN);
        let mut avait_ancien = false;
        let etape = (|| -> io::Result<()> {
            copier_contenu(&de, &nouveau)?;
            if place.exists() {
                let _ = fs::remove_file(&ancien);
                fs::rename(&place, &ancien)?;
                avait_ancien = true;
            }
            fs::rename(&nouveau, &place)
        })();
        if let Err(e) = etape {
            let _ = fs::remove_file(&nouveau);
            // Le fichier en place avait déjà été mis de côté : il reprend sa place.
            if avait_ancien && !place.exists() {
                let _ = fs::rename(&ancien, &place);
            }
            for (fait, avait) in faits.iter().rev() {
                let _ = fs::remove_file(fait);
                if *avait {
                    let _ = fs::rename(suffixe(fait, SUFFIXE_ANCIEN), fait);
                }
            }
            return Err(Echec(format!(
                "« {nom} » n'a pas pu être remplacé : {e}. Rien n'a été changé."
            )));
        }
        faits.push((place, avait_ancien));
    }
    if faits.is_empty() {
        return Err(Echec("Aucun fichier à installer.".to_owned()));
    }
    Ok(())
}

/// Retire les fichiers « .ancien » laissés par un remplacement, une fois l'ancienne version arrêtée.
pub fn nettoyer(programme: &Path) {
    let Ok(entrees) = fs::read_dir(programme) else {
        return;
    };
    for entree in entrees.flatten() {
        if entree.file_name().to_string_lossy().ends_with(SUFFIXE_ANCIEN) {
            // Encore utilisé : le prochain ménage le retirera.
            let _ = fs::remove_file(entree.path());
        }
    }
}

fn suffixe(chemin: &Path, ajout: &str) -> PathBuf {
    let mut nom = chemin.as_os_str().to_owned();
    nom.push(ajout);
    PathBuf::from(nom)
}

/// Dossier de travail resté : il sera retiré au prochain passage.
fn supprimer_dossier(dossier: &Path) {
    if dossier.exists() {
        let _ = fs::remove_dir_all(dossier);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un zip décompressé : l'exe, une bibliothèque, BUILDINFO.txt et fichiers.txt.
    fn zip(dossier: &Path, version: &str, contenu_exe: &str) {
        fs::create_dir_all(dossier).unwrap();
        fs::write(dossier.join(nom_exe()), contenu_exe).unwrap();
        fs::write(dossier.join("LICENCES-TIERS.txt"), "licences").unwrap();
        fs::write(
            dossier.join(INFOS_BUILD),
            format!("{} {version}\nCommit : abc\n", identite::nom()),
        )
        .unwrap();
        let liste = [INFOS_BUILD.to_owned(), "LICENCES-TIERS.txt".to_owned(), nom_exe()].join("\n");
        fs::write(dossier.join(LISTE), liste).unwrap();
    }

    fn chemins(racine: &Path) -> Chemins {
        Chemins::du_dossier(&Dossier::a(racine))
    }

    #[test]
    fn la_liste_refuse_un_nom_qui_sortirait_du_dossier() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(lire_liste(temp.path()).unwrap(), None);
        for liste in [
            format!("..\\{}\n", nom_exe()),
            format!("{}\nsous/dossier.dll\n", nom_exe()),
            "autre.exe\n".to_owned(),
            format!("{}\n{LISTE}\n", nom_exe()),
        ] {
            fs::write(temp.path().join(LISTE), liste).unwrap();
            assert_eq!(lire_liste(temp.path()).unwrap(), None);
        }
        fs::write(
            temp.path().join(LISTE),
            format!("\n {} \nBUILDINFO.txt\n", nom_exe()),
        )
        .unwrap();
        assert_eq!(
            lire_liste(temp.path()).unwrap(),
            Some(vec![nom_exe(), "BUILDINFO.txt".to_owned()])
        );
    }

    #[test]
    fn installer_range_les_fichiers_et_garde_la_version_precedente() {
        let temp = tempfile::tempdir().unwrap();
        let chemins = chemins(&temp.path().join("donnees"));

        let premier = temp.path().join("telechargements").join("v1");
        zip(&premier, "1.0.0", "exe 1");
        let installe = installer(&premier.join(nom_exe()), &chemins).unwrap();
        assert_eq!(installe, chemins.programme.join(nom_exe()));
        assert_eq!(fs::read_to_string(&installe).unwrap(), "exe 1");
        assert!(chemins.programme.join(LISTE).is_file());
        assert!(!chemins.travail.exists(), "le dossier de travail est vidé");
        assert_eq!(version_installee(&chemins.programme).as_deref(), Some("1.0.0"));

        let second = temp.path().join("telechargements").join("v2");
        zip(&second, "1.1.0", "exe 2");
        // Lancé sous un autre nom (téléchargé deux fois) : installé sous le bon.
        fs::rename(second.join(nom_exe()), second.join("copie (1).exe")).unwrap();
        installer(&second.join("copie (1).exe"), &chemins).unwrap();
        assert_eq!(fs::read_to_string(&installe).unwrap(), "exe 2");
        let gardee = chemins.versions.join("1.0.0");
        assert_eq!(fs::read_to_string(gardee.join(nom_exe())).unwrap(), "exe 1");
        assert!(chemins.programme.join(format!("{}.ancien", nom_exe())).is_file());
        nettoyer(&chemins.programme);
        assert!(!chemins.programme.join(format!("{}.ancien", nom_exe())).exists());
    }

    #[test]
    fn une_version_que_le_socle_n_a_pas_installee_est_mise_de_cote_entiere() {
        let temp = tempfile::tempdir().unwrap();
        let chemins = chemins(&temp.path().join("donnees"));
        let precedent = suffixe(&chemins.programme, SUFFIXE_PRECEDENT);
        let ancienne = |racine: &Path, contenu: &str| {
            fs::create_dir_all(racine.join("python")).unwrap();
            fs::write(racine.join(nom_exe()), contenu).unwrap();
            fs::write(racine.join("python").join("python.exe"), "py").unwrap();
        };
        ancienne(&chemins.programme, "v2");
        assert_eq!(a_mettre_de_cote(&chemins.programme), Some(precedent.clone()));

        let source = temp.path().join("zip");
        zip(&source, "3.0.0", "exe 3");
        installer(&source.join(nom_exe()), &chemins).unwrap();
        assert_eq!(fs::read_to_string(precedent.join(nom_exe())).unwrap(), "v2");
        assert!(precedent.join("python").join("python.exe").is_file());
        assert!(!chemins.programme.join("python").exists(), "rien n'est mélangé");
        assert_eq!(
            a_mettre_de_cote(&chemins.programme),
            None,
            "le socle l'a installée"
        );

        // Une seconde ancienne version ne remplace pas la première.
        fs::remove_dir_all(&chemins.programme).unwrap();
        ancienne(&chemins.programme, "v2 bis");
        installer(&source.join(nom_exe()), &chemins).unwrap();
        assert_eq!(fs::read_to_string(precedent.join(nom_exe())).unwrap(), "v2");
        let second = suffixe(&precedent, "-2");
        assert_eq!(fs::read_to_string(second.join(nom_exe())).unwrap(), "v2 bis");
    }

    #[test]
    fn une_appli_elevee_s_installe_dans_son_dossier_reserve() {
        let temp = tempfile::tempdir().unwrap();
        let reserve = temp.path().join("Program Files").join("Aria-Essai");
        let dossier = Dossier::a(temp.path().join("donnees")).avec_programme_reserve(reserve.clone());
        let chemins = Chemins::du_dossier(&dossier);
        // Ce que l'appli y range avant même d'être installée : son cache d'affichage.
        fs::create_dir_all(dossier.cache_webview()).unwrap();
        let source = temp.path().join("zip");
        zip(&source, "1.0.0", "exe 1");
        let installe = installer(&source.join(nom_exe()), &chemins).unwrap();
        assert_eq!(installe, reserve.join(nom_exe()));
        assert_eq!(fs::read_to_string(&installe).unwrap(), "exe 1");
        assert!(dossier.cache_webview().is_dir());
        assert!(
            !suffixe(&reserve, SUFFIXE_PRECEDENT).exists(),
            "rien n'est mis de côté"
        );
    }

    #[test]
    fn rien_n_est_mis_de_cote_sans_ancienne_version_et_un_echec_la_remet() {
        let temp = tempfile::tempdir().unwrap();
        let programme = temp.path().join("programme");
        assert_eq!(a_mettre_de_cote(&programme), None);
        fs::create_dir_all(&programme).unwrap();
        assert_eq!(a_mettre_de_cote(&programme), None, "un dossier vide");

        let de_cote = suffixe(&programme, SUFFIXE_PRECEDENT);
        fs::create_dir_all(&de_cote).unwrap();
        fs::write(de_cote.join("ancien.txt"), "x").unwrap();
        fs::write(programme.join("nouveau.txt"), "y").unwrap();
        remettre(&programme, &de_cote);
        assert!(programme.join("ancien.txt").is_file());
        assert!(!programme.join("nouveau.txt").exists());
        assert!(!de_cote.exists());
    }

    #[test]
    fn un_zip_incomplet_ne_change_rien() {
        let temp = tempfile::tempdir().unwrap();
        let chemins = chemins(&temp.path().join("donnees"));
        let source = temp.path().join("zip");
        zip(&source, "1.0.0", "exe");
        fs::remove_file(source.join("LICENCES-TIERS.txt")).unwrap();
        let echec = installer(&source.join(nom_exe()), &chemins).unwrap_err();
        assert!(echec.0.contains("LICENCES-TIERS.txt"), "{echec}");
        assert!(!chemins.programme.exists());

        fs::remove_file(source.join(LISTE)).unwrap();
        assert!(
            installer(&source.join(nom_exe()), &chemins)
                .unwrap_err()
                .0
                .contains(LISTE)
        );
    }

    #[test]
    fn echanger_defait_tout_a_la_premiere_erreur() {
        let temp = tempfile::tempdir().unwrap();
        let (source, cible) = (temp.path().join("source"), temp.path().join("cible"));
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&cible).unwrap();
        fs::write(source.join("a.txt"), "neuf a").unwrap();
        fs::write(source.join("b.txt"), "neuf b").unwrap();
        fs::write(cible.join("a.txt"), "vieux a").unwrap();
        // La copie de b.txt échoue : un dossier occupe déjà le nom de sa copie de travail.
        fs::create_dir_all(cible.join("b.txt.nouveau").join("plein")).unwrap();
        let noms = vec!["a.txt".to_owned(), "b.txt".to_owned()];
        assert!(echanger(&source, &cible, &noms).is_err());
        assert_eq!(fs::read_to_string(cible.join("a.txt")).unwrap(), "vieux a");
        assert!(!cible.join("a.txt.ancien").exists());
        assert!(!cible.join("a.txt.nouveau").exists());
    }

    #[test]
    fn la_place_de_l_exe() {
        let temp = tempfile::tempdir().unwrap();
        let programme = temp.path().join("programme");
        fs::create_dir_all(&programme).unwrap();
        assert_eq!(place_de(&programme.join(nom_exe()), &programme), Place::Installee);
        assert_eq!(
            place_de(&temp.path().join(nom_exe()), &programme),
            Place::Ailleurs
        );
    }

    #[test]
    fn le_lancement_suit_l_origine_de_l_exe() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        let source = temp.path().join("zip");
        zip(&source, "1.0.0", "exe");
        let exe = source.join(nom_exe());
        let temporaire = temp.path().join("temp");
        assert_eq!(
            lancement(&exe, &dossier, Some(&temporaire)),
            Lancement::AInstaller
        );
        // Installée : l'appli s'ouvre.
        fs::create_dir_all(dossier.programme()).unwrap();
        assert_eq!(
            lancement(&dossier.programme().join(nom_exe()), &dossier, None),
            Lancement::Installee
        );
        // Un fichier de la liste manque : zip décompressé à moitié.
        let liste = lire_liste(&source).unwrap().unwrap();
        let autre = liste.iter().find(|n| **n != nom_exe()).cloned();
        if let Some(autre) = autre {
            fs::remove_file(source.join(autre)).unwrap();
            assert_eq!(lancement(&exe, &dossier, None), Lancement::ADecompresser);
        }
        // Sans liste : exe compilé à la main.
        fs::remove_file(source.join(LISTE)).unwrap();
        assert_eq!(lancement(&exe, &dossier, None), Lancement::Developpement);
        // Le même exe, extrait par l'aperçu du zip : à décompresser d'abord.
        let apercu = temporaire
            .join("Temp1_Aria-Essai-1.0.0.zip")
            .join("Aria-Essai-1.0.0");
        fs::create_dir_all(&apercu).unwrap();
        fs::write(apercu.join(nom_exe()), "exe").unwrap();
        assert_eq!(
            lancement(&apercu.join(nom_exe()), &dossier, Some(&temporaire)),
            Lancement::ADecompresser
        );
        // Ailleurs dans le dossier temporaire, sans liste complète : à décompresser aussi.
        let ailleurs = temporaire.join("7zO1234");
        fs::create_dir_all(&ailleurs).unwrap();
        fs::write(ailleurs.join(nom_exe()), "exe").unwrap();
        assert_eq!(
            lancement(&ailleurs.join(nom_exe()), &dossier, Some(&temporaire)),
            Lancement::ADecompresser
        );
    }

    #[test]
    fn les_dossiers_d_apercu_se_reconnaissent() {
        let chemin = |parties: &[&str]| parties.iter().collect::<PathBuf>();
        for parties in [
            ["Temp", "Temp1_Aria-X-1.0.0.zip", "Aria-X.exe"],
            ["tmp", "temp12_a.zip", "x"],
        ] {
            assert!(dossier_d_apercu(&chemin(&parties)), "{parties:?}");
        }
        for parties in [
            ["Downloads", "Aria-X-1.0.0", "Aria-X.exe"],
            ["tmp", "Temp_a.zip", "x"],
            ["tmp", "Tempx_a.zip", "x"],
            ["tmp", "Temp1_a.rar", "x"],
        ] {
            assert!(!dossier_d_apercu(&chemin(&parties)), "{parties:?}");
        }
    }

    #[test]
    fn une_version_d_essai_installee_est_reconnue() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join(nom_exe()), "exe").unwrap();
        for (ligne, attendue) in [
            ("Aria-Essai 1.0.0-essai.6", "1.0.0-essai.6"),
            ("Aria-Essai 1.0.0", "1.0.0"),
            // Ce qui n'est pas une version ne nomme jamais un dossier.
            ("Aria-Essai 1.0.0-essai.0", "precedente"),
            ("Aria-Essai 1.0.0-beta.1", "precedente"),
            ("Aria-Essai 1.0.0-essai.1\\..\\..", "precedente"),
        ] {
            fs::write(temp.path().join(INFOS_BUILD), format!("{ligne}\n")).unwrap();
            assert_eq!(
                version_installee(temp.path()).as_deref(),
                Some(attendue),
                "{ligne}"
            );
        }
    }

    #[test]
    fn version_illisible_garde_quand_meme() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join(nom_exe()), "exe").unwrap();
        assert_eq!(version_installee(temp.path()).as_deref(), Some("precedente"));
        assert_eq!(version_installee(&temp.path().join("vide")), None);
    }
}
