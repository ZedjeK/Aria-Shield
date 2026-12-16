//! Les fichiers récents d'une appli à documents (module `fichiers`, déclarés par `Appli::fichiers_recents`) : les
//! derniers fichiers ouverts, le plus récent d'abord, dans `recents.json` du dossier de données.
//!
//! Seul le cœur écrit cette liste, et seulement avec un chemin que l'utilisateur a désigné (`fenetre::fichiers`
//! le vérifie) : l'interface ne peut pas y glisser un fichier qu'il n'a jamais ouvert. Rouvrir un fichier de la liste
//! le rend de nouveau accessible, sans repasser par la fenêtre « Ouvrir ».
//!
//! La liste se lit avec tolérance : un fichier absent ou illisible donne une liste vide, jamais une erreur.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::donnees::ecrire_entier;
use crate::{Dossier, Erreur, installation};

pub use crate::donnees::FICHIER_RECENTS;

/// Le plus grand nombre de fichiers gardés (le réglage `fichiersRecents` en reste là).
pub const MAXIMUM: u32 = crate::reglages::FICHIERS_RECENTS_MAX;

/// Ce qu'écrit `recents.json`.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Contenu {
    chemins: Vec<PathBuf>,
}

fn chemin_liste(dossier: &Dossier) -> PathBuf {
    dossier.racine().join(FICHIER_RECENTS)
}

/// Les deux chemins désignent-ils le même fichier ? Sans tenir compte de la casse, comme Windows.
fn meme(a: &Path, b: &Path) -> bool {
    installation::chemin_comparable(a) == installation::chemin_comparable(b)
}

/// La liste avec ce chemin en tête : retiré d'où il était, puis coupée à `nombre`.
#[must_use]
pub fn avec_en_tete(liste: Vec<PathBuf>, chemin: &Path, nombre: u32) -> Vec<PathBuf> {
    let garder = usize::try_from(nombre.clamp(1, MAXIMUM)).unwrap_or(1);
    let mut nouvelle = Vec::with_capacity(garder);
    nouvelle.push(chemin.to_path_buf());
    nouvelle.extend(liste.into_iter().filter(|c| !meme(c, chemin)));
    nouvelle.truncate(garder);
    nouvelle
}

/// Le chemin est-il dans la liste ?
#[must_use]
pub fn contient(liste: &[PathBuf], chemin: &Path) -> bool {
    liste.iter().any(|c| meme(c, chemin))
}

/// La liste, le plus récent d'abord ; vide si le fichier manque ou ne se lit pas.
#[must_use]
pub fn lire(dossier: &Dossier) -> Vec<PathBuf> {
    fs::read(chemin_liste(dossier))
        .ok()
        .and_then(|octets| serde_json::from_slice::<Contenu>(&octets).ok())
        .map(|contenu| contenu.chemins.into_iter().filter(|c| c.is_absolute()).collect())
        .unwrap_or_default()
}

fn ecrire(dossier: &Dossier, chemins: Vec<PathBuf>) -> Result<(), Erreur> {
    let chemin = chemin_liste(dossier);
    let texte = serde_json::to_vec_pretty(&Contenu { chemins })
        .map_err(|e| Erreur::fichier("mise en forme de", &chemin, io::Error::from(e)))?;
    ecrire_entier(&chemin, &texte)
}

/// Met ce fichier en tête de la liste, qui garde au plus `nombre` fichiers. Le chemin doit être complet.
///
/// # Errors
/// Un chemin incomplet, ou l'écriture de `recents.json`.
pub fn noter(dossier: &Dossier, chemin: &Path, nombre: u32) -> Result<(), Erreur> {
    if !chemin.is_absolute() {
        return Err(Erreur::fichier(
            "fichier récent refusé (chemin complet attendu) :",
            chemin,
            io::Error::from(io::ErrorKind::InvalidInput),
        ));
    }
    ecrire(dossier, avec_en_tete(lire(dossier), chemin, nombre))
}

/// Coupe la liste à `nombre` fichiers, quand le réglage baisse.
///
/// # Errors
/// L'écriture de `recents.json`.
pub fn couper(dossier: &Dossier, nombre: u32) -> Result<(), Erreur> {
    let mut liste = lire(dossier);
    let garder = usize::try_from(nombre.clamp(1, MAXIMUM)).unwrap_or(1);
    if liste.len() <= garder {
        return Ok(());
    }
    liste.truncate(garder);
    ecrire(dossier, liste)
}

/// Vide la liste.
///
/// # Errors
/// L'écriture de `recents.json`.
pub fn vider(dossier: &Dossier) -> Result<(), Erreur> {
    ecrire(dossier, Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier() -> (tempfile::TempDir, Dossier) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        (temp, dossier)
    }

    #[test]
    fn le_dernier_ouvert_passe_en_tete_sans_doublon() {
        let a = PathBuf::from(r"C:\Docs\a.md");
        let b = PathBuf::from(r"C:\Docs\b.md");
        let liste = avec_en_tete(vec![a.clone(), b.clone()], Path::new(r"c:\docs\B.MD"), 20);
        assert_eq!(liste, vec![PathBuf::from(r"c:\docs\B.MD"), a]);
    }

    #[test]
    fn la_liste_se_coupe_au_nombre_regle() {
        let liste: Vec<PathBuf> = (0..30)
            .map(|i| PathBuf::from(format!(r"C:\Docs\{i}.md")))
            .collect();
        assert_eq!(
            avec_en_tete(liste.clone(), Path::new(r"C:\Docs\neuf.md"), 10).len(),
            10
        );
        // Un réglage hors bornes est ramené entre 1 et le maximum.
        assert_eq!(avec_en_tete(liste, Path::new(r"C:\Docs\neuf.md"), 0).len(), 1);
    }

    #[test]
    fn noter_puis_lire_garde_l_ordre_et_vider_efface() {
        let (_temp, dossier) = dossier();
        assert!(lire(&dossier).is_empty());
        let un = std::env::temp_dir().join("un.md");
        let deux = std::env::temp_dir().join("deux.md");
        noter(&dossier, &un, 20).unwrap();
        noter(&dossier, &deux, 20).unwrap();
        assert_eq!(lire(&dossier), vec![deux.clone(), un.clone()]);
        assert!(contient(&lire(&dossier), &un));
        couper(&dossier, 1).unwrap();
        assert_eq!(lire(&dossier), vec![deux]);
        vider(&dossier).unwrap();
        assert!(lire(&dossier).is_empty());
    }

    #[test]
    fn un_chemin_incomplet_est_refuse() {
        let (_temp, dossier) = dossier();
        assert!(noter(&dossier, Path::new("relatif.md"), 20).is_err());
        assert!(lire(&dossier).is_empty());
    }

    #[test]
    fn une_liste_illisible_se_lit_vide_et_ignore_les_chemins_incomplets() {
        let (_temp, dossier) = dossier();
        fs::write(dossier.racine().join(FICHIER_RECENTS), "pas du json").unwrap();
        assert!(lire(&dossier).is_empty());
        let complet = std::env::temp_dir().join("note.md");
        let texte = serde_json::json!({ "chemins": ["relatif.md", complet] }).to_string();
        fs::write(dossier.racine().join(FICHIER_RECENTS), texte).unwrap();
        assert_eq!(lire(&dossier), vec![complet]);
    }
}
