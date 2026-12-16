//! Reprise des données d'une ancienne version de l'appli (autre dossier, autre format), une seule fois : l'ancien
//! dossier est d'abord copié dans `sauvegardes\reprise-<date>\`, l'appli reprend depuis cette copie, et l'ancien
//! dossier n'est jamais modifié. Ce qui n'a pas pu être repris est noté et dit (contrat, « Reprise des données »).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Dossier, installation, journal};

/// Le témoin de la reprise, dans `sauvegardes\` : sa présence dit qu'elle a eu lieu.
pub const TEMOIN: &str = "reprise.json";

/// Ce que la reprise a fait.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bilan {
    /// L'ancien dossier.
    pub ancien: String,
    /// La copie de l'ancien dossier, d'où l'appli a repris ; vide s'il n'y avait rien.
    pub copie: String,
    /// Ce qui a été repris, une ligne par élément.
    pub repris: Vec<String>,
    /// Ce qui n'a pas pu l'être, avec la raison.
    pub non_repris: Vec<String>,
}

/// Le bilan de la reprise déjà faite ; `None` si elle n'a pas eu lieu.
pub fn bilan(dossier: &Dossier) -> Option<Bilan> {
    let texte = fs::read_to_string(dossier.sauvegardes().join(TEMOIN)).ok()?;
    serde_json::from_str(&texte).ok()
}

/// `enfant` est-il `parent` lui-même ou rangé dedans ? Chemins comparés comme Windows, sans tenir compte de la casse.
pub(crate) fn est_dans(enfant: &str, parent: &str) -> bool {
    enfant == parent
        || enfant
            .strip_prefix(parent)
            .is_some_and(|reste| reste.starts_with(['\\', '/']))
}

/// Copie un dossier et tout ce qu'il contient, sauf les dossiers de `exclus` (sous leur forme comparable, voir
/// `installation::chemin_comparable`) et tout dossier qui contient `vers` : sinon la copie se recopierait sans fin.
/// Les liens ne sont pas suivis.
pub(crate) fn copier_dossier(de: &Path, vers: &Path, exclus: &[String]) -> io::Result<()> {
    fs::create_dir_all(vers)?;
    let destination = installation::chemin_comparable(vers);
    for entree in fs::read_dir(de)? {
        let entree = entree?;
        let genre = entree.file_type()?;
        let cible = vers.join(entree.file_name());
        if genre.is_dir() {
            let source = installation::chemin_comparable(&entree.path());
            if exclus.contains(&source) || est_dans(&destination, &source) {
                continue;
            }
            copier_dossier(&entree.path(), &cible, exclus)?;
        } else if genre.is_file() {
            fs::copy(entree.path(), &cible)?;
        }
    }
    Ok(())
}

/// Ce que la copie laisse de côté. Reprise sur place (l'ancien dossier est le dossier de données lui-même, comme
/// quand une appli passe sur le socle en gardant son `.Aria-<Nom>`) : les dossiers que le socle gère, `sauvegardes\`
/// (où va la copie), `cache\` et `programme\`. Ailleurs : rien.
fn exclus(dossier: &Dossier, ancien: &Path) -> Vec<String> {
    if !installation::meme_dossier(ancien, dossier.racine()) {
        return Vec::new();
    }
    // `programme\` du profil compte aussi pour une appli élevée, dont le programme est ailleurs.
    [
        dossier.sauvegardes(),
        dossier.cache(),
        dossier.programme(),
        dossier.racine().join(crate::donnees::DOSSIER_PROGRAMME),
    ]
    .iter()
    .map(|d| installation::chemin_comparable(d))
    .collect()
}

/// Reprend une seule fois les données de l'ancien dossier `ancien` : le copie, appelle `reprendre` sur la copie,
/// puis note le bilan au journal et dans le témoin. Rien si la reprise a déjà eu lieu ; un bilan vide si l'ancien
/// dossier n'existe pas.
///
/// `reprendre` reçoit la copie et le dossier de données, et remplit `repris` et `non_repris`.
///
/// `ancien` peut être le dossier de données lui-même (reprise sur place) : la copie laisse alors de côté
/// `sauvegardes\`, `cache\` et `programme\`, que le socle gère. Elle ne recopie jamais le dossier où elle s'écrit.
///
/// # Errors
/// La copie de l'ancien dossier ou l'écriture du témoin échouent : rien n'est repris, aucune copie partielle ne reste,
/// et la reprise sera retentée au prochain lancement.
pub fn une_fois(
    dossier: &Dossier,
    ancien: &Path,
    reprendre: impl FnOnce(&Path, &Dossier, &mut Bilan),
) -> Result<Option<Bilan>, String> {
    if bilan(dossier).is_some() {
        return Ok(None);
    }
    let mut bilan = Bilan {
        ancien: ancien.display().to_string(),
        ..Bilan::default()
    };
    if ancien.is_dir() {
        let horodatage = crate::maintenant().unix_timestamp();
        let copie: PathBuf = dossier.sauvegardes().join(format!("reprise-{horodatage}"));
        if let Err(e) = copier_dossier(ancien, &copie, &exclus(dossier, ancien)) {
            // Pas de copie à moitié : la reprise est retentée au prochain lancement, et en laisserait une de plus à
            // chaque fois.
            let _ = fs::remove_dir_all(&copie);
            return Err(format!("l'ancien dossier n'a pas pu être copié : {e}"));
        }
        bilan.copie = copie.display().to_string();
        reprendre(&copie, dossier, &mut bilan);
    }
    fs::create_dir_all(dossier.sauvegardes()).map_err(|e| e.to_string())?;
    let texte = serde_json::to_string_pretty(&bilan).map_err(|e| e.to_string())?;
    crate::donnees::ecrire_entier(&dossier.sauvegardes().join(TEMOIN), texte.as_bytes())
        .map_err(|e| e.to_string())?;
    let resume = if bilan.copie.is_empty() {
        format!("rien à reprendre ({} n'existe pas)", bilan.ancien)
    } else {
        format!(
            "{} élément(s) repris, {} non repris, depuis une copie de {}",
            bilan.repris.len(),
            bilan.non_repris.len(),
            bilan.ancien
        )
    };
    journal::consigner(dossier, "reprise", &resume);
    for ligne in &bilan.non_repris {
        journal::consigner(dossier, "reprise", &format!("non repris : {ligne}"));
    }
    Ok(Some(bilan))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une copie qui échoue en route ne laisse pas sa moitié dans `sauvegardes\`, et la reprise est retentée au
    /// prochain lancement : sinon chaque lancement en ajoute une, et le disque se remplit sans un mot.
    #[cfg(windows)]
    #[test]
    fn une_copie_qui_echoue_ne_laisse_pas_sa_moitie() {
        use std::os::windows::fs::OpenOptionsExt;
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        let ancien = temp.path().join("ancien");
        fs::create_dir_all(&ancien).unwrap();
        fs::write(ancien.join("a.txt"), "a").unwrap();
        fs::write(ancien.join("b.txt"), "b").unwrap();
        // Un fichier tenu ouvert sans partage : la copie ne peut pas le lire.
        let _tenu = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(ancien.join("b.txt"))
            .unwrap();
        let erreur = une_fois(&dossier, &ancien, |_, _, _| {
            panic!("la reprise ne part pas d'une copie incomplète")
        })
        .unwrap_err();
        assert!(erreur.contains("copié"), "{erreur}");
        let restes: Vec<String> = fs::read_dir(dossier.sauvegardes())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(restes.iter().all(|n| !n.starts_with("reprise-")), "{restes:?}");
        assert!(bilan(&dossier).is_none(), "la reprise sera retentée");
    }

    #[test]
    fn la_reprise_part_d_une_copie_et_ne_se_fait_qu_une_fois() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        let ancien = temp.path().join("ancien");
        fs::create_dir_all(ancien.join("sous")).unwrap();
        fs::write(ancien.join("config.ini"), "a=1").unwrap();
        fs::write(ancien.join("sous").join("illisible.bin"), "?").unwrap();
        let bilan = une_fois(&dossier, &ancien, |copie, _, bilan| {
            assert!(copie.join("config.ini").is_file());
            // La copie peut être modifiée : l'ancien dossier, jamais.
            fs::write(copie.join("config.ini"), "touche").unwrap();
            bilan.repris.push("config.ini".to_owned());
            bilan
                .non_repris
                .push("sous/illisible.bin : format inconnu".to_owned());
        })
        .unwrap()
        .unwrap();
        assert_eq!(fs::read_to_string(ancien.join("config.ini")).unwrap(), "a=1");
        assert_eq!(bilan.repris, ["config.ini"]);
        assert_eq!(super::bilan(&dossier), Some(bilan));
        let encore = une_fois(&dossier, &ancien, |_, _, _| panic!("déjà faite")).unwrap();
        assert_eq!(encore, None);
    }

    #[test]
    fn la_reprise_sur_place_ne_recopie_pas_les_dossiers_du_socle() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        let racine = dossier.racine().to_path_buf();
        fs::write(racine.join("config.json"), "{}").unwrap();
        fs::create_dir_all(racine.join("data")).unwrap();
        fs::write(racine.join("data").join("db.sqlite3"), "coffre").unwrap();
        fs::write(dossier.sauvegardes().join("ancienne.zip"), "z").unwrap();
        fs::write(dossier.cache().join("vue.bin"), "c").unwrap();
        fs::create_dir_all(dossier.programme()).unwrap();
        fs::write(dossier.programme().join("Aria-Essai.exe"), "exe").unwrap();
        let bilan = une_fois(&dossier, &racine, |copie, _, bilan| {
            assert!(copie.join("config.json").is_file());
            assert!(copie.join("data").join("db.sqlite3").is_file());
            for socle in ["sauvegardes", "cache", "programme"] {
                assert!(!copie.join(socle).exists(), "{socle} ne doit pas être copié");
            }
            bilan.repris.push("config.json".to_owned());
        })
        .unwrap()
        .unwrap();
        assert_eq!(bilan.repris, ["config.json"]);
        // La copie est la seule entrée nouvelle de sauvegardes\, à côté de ce qui y était et du témoin.
        let mut entrees: Vec<String> = fs::read_dir(dossier.sauvegardes())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        entrees.sort();
        assert_eq!(entrees.len(), 3, "{entrees:?}");
        assert!(entrees.iter().any(|e| e.starts_with("reprise-")));
    }

    #[test]
    fn un_ancien_dossier_qui_contient_le_dossier_de_donnees_ne_boucle_pas() {
        let temp = tempfile::tempdir().unwrap();
        let ancien = temp.path().join("ancien");
        let dossier = Dossier::a(ancien.join("donnees"));
        dossier.preparer().unwrap();
        fs::write(ancien.join("config.ini"), "a=1").unwrap();
        let bilan = une_fois(&dossier, &ancien, |copie, _, _| {
            assert!(copie.join("config.ini").is_file());
            assert!(!copie.join("donnees").exists());
        })
        .unwrap()
        .unwrap();
        assert!(!bilan.copie.is_empty());
    }

    #[test]
    fn est_dans_compare_des_dossiers_entiers() {
        assert!(est_dans(r"c:\a\b", r"c:\a"));
        assert!(est_dans(r"c:\a", r"c:\a"));
        assert!(!est_dans(r"c:\ab", r"c:\a"));
        assert!(!est_dans(r"c:\a", r"c:\a\b"));
    }

    #[test]
    fn sans_ancien_dossier_le_bilan_est_vide() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        let bilan = une_fois(&dossier, &temp.path().join("absent"), |_, _, _| {
            panic!("rien à reprendre")
        })
        .unwrap()
        .unwrap();
        assert!(bilan.copie.is_empty() && bilan.repris.is_empty());
    }
}
