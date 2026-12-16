//! Le crochet de panique, de bout en bout, dans son propre exécutable de test : il change le crochet de tout le
//! processus, ce qui gênerait les tests du socle s'il tournait avec eux.

use std::panic;
use std::sync::{Arc, Mutex};

use aria_coeur::{Dossier, journal, plantage};

#[test]
fn une_panique_est_notee_au_journal_puis_montree() {
    let temp = tempfile::tempdir().unwrap();
    let dossier = Dossier::a(temp.path());
    dossier.preparer().unwrap();
    let montree = Arc::new(Mutex::new(String::new()));
    let copie = Arc::clone(&montree);
    plantage::noter(dossier.clone(), move |ligne| {
        if let Ok(mut texte) = copie.lock() {
            texte.push_str(ligne);
        }
    });

    let resultat = panic::catch_unwind(|| panic!("le fournisseur TLS manque"));
    assert!(resultat.is_err());

    let derniere = journal::lire(&dossier).pop().unwrap();
    assert_eq!(derniere.genre, plantage::GENRE);
    assert!(
        derniere.bilan.starts_with("le fournisseur TLS manque ("),
        "{}",
        derniere.bilan
    );
    assert!(derniere.bilan.contains("plantage.rs:"), "{}", derniere.bilan);
    assert_eq!(*montree.lock().unwrap(), derniere.bilan);
}
