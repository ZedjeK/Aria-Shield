//! DPAPI refuse de chiffrer tant que l'appli n'a pas défini son identité, dans son propre exécutable de test :
//! l'identité se définit une seule fois par processus, et les tests du socle gardent l'identité « Essai ».
#![cfg(windows)]

use aria_coeur::identite::{self, Identite};
use aria_coeur::secrets::{Coffre, Dpapi, Protection};
use aria_coeur::{Dossier, Erreur};

#[test]
fn un_secret_ne_se_chiffre_qu_une_fois_l_identite_definie() {
    let temp = tempfile::tempdir().unwrap();
    let dossier = Dossier::a(temp.path());
    dossier.preparer().unwrap();
    let coffre = Coffre::du_dossier(&dossier, &Dpapi);

    // Avant identite::definir : refusé, rien n'est écrit.
    assert!(!identite::est_definie());
    assert!(Dpapi.proteger(b"jeton").is_err());
    assert!(matches!(
        coffre.enregistrer("jeton", "abc"),
        Err(Erreur::Fichier { .. })
    ));
    assert_eq!(coffre.lire("jeton").unwrap(), None);

    identite::definir(Identite {
        nom: "Atlas",
        promesse: "Une appli d'essai.",
        version: "1.0.0",
        en_fond: false,
    })
    .unwrap();
    assert!(identite::est_definie());
    coffre.enregistrer("jeton", "abc").unwrap();
    assert_eq!(coffre.lire("jeton").unwrap().as_deref(), Some("abc"));
}
