/// Les commandes que la fenêtre du socle expose à l'interface. Une seule liste, lue par build.rs (qui la publie à
/// l'appli) et par `gestionnaire` (qui y aiguille les appels) : une commande ajoutée au socle s'ajoute ici et dans
/// `tauri::generate_handler!` de `fenetre::commandes_du_socle`, et les tests vérifient que les deux se suivent.
///
/// Chaque nom commence par `socle_`, préfixe réservé au socle (`#[tauri::command(rename = "socle_…")]`) : le socle
/// répond avant l'appli, et une commande d'appli de même nom ne serait plus jamais appelée.
pub const COMMANDES: &[&str] = &[
    "socle_identite",
    "socle_lire_reglages",
    "socle_enregistrer_reglages",
    "socle_lire_journal",
    "socle_quitter",
    "socle_diagnostic",
    "socle_gardes",
    "socle_lire_demarrage_auto",
    "socle_regler_demarrage_auto",
    "socle_etat_menu",
    "socle_action_menu",
    "socle_action_menu_appli",
    "socle_taille_menu",
    "socle_infos_installation",
    "socle_installer",
    "socle_refuser_installation",
    "socle_mise_a_jour_disponible",
    "socle_chercher_mise_a_jour",
    "socle_voir_notes",
    "socle_installer_mise_a_jour",
    "socle_desinstaller",
    "socle_fermer_apres_desinstallation",
    "socle_lister_sauvegardes",
    "socle_restaurer_sauvegarde",
    "socle_comparer_sauvegarde",
    "socle_bilan_reprise",
    "socle_fenetre_affichee",
    "socle_interface_montee",
    "socle_erreur_interface",
    "socle_apercu_ancienne_version",
    "socle_ranger_ancienne_version",
    "socle_ancienne_version_proposee",
    "socle_annuler_tache",
];

/// Les commandes du module « Fichiers et dossiers », présentes seulement avec la fonction `fichiers`.
// Lue par build.rs et, avec la fonction, par l'aiguillage des appels : sans elle, seulement par build.rs.
#[allow(dead_code)]
pub const COMMANDES_FICHIERS: &[&str] = &[
    "socle_choisir_fichiers",
    "socle_choisir_dossier",
    "socle_choisir_enregistrement",
    "socle_fichiers_ouverts",
    "socle_lire_associations",
    "socle_regler_association",
    "socle_lire_recents",
    "socle_noter_recent",
    "socle_rouvrir_recent",
    "socle_vider_recents",
];

/// Les commandes du module « Notifications », présentes seulement avec la fonction `notifications`.
// Lue par build.rs et, avec la fonction, par l'aiguillage des appels.
#[allow(dead_code)]
pub const COMMANDES_NOTIFICATIONS: &[&str] = &["socle_notifier"];

/// Les commandes du module « Liens », présentes seulement avec la fonction `liens`.
// Lue par build.rs et, avec la fonction, par l'aiguillage des appels.
#[allow(dead_code)]
pub const COMMANDES_LIENS: &[&str] = &["socle_ouvrir_lien"];

/// Les commandes du module « Raccourcis clavier globaux », présentes seulement avec la fonction `raccourcis`.
// Lue par build.rs et, avec la fonction, par l'aiguillage des appels.
#[allow(dead_code)]
pub const COMMANDES_RACCOURCIS: &[&str] = &["socle_lire_raccourcis", "socle_regler_raccourci"];

/// Les commandes du module « Échanges entre applis », présentes seulement avec la fonction `echanges`.
// Lue par build.rs et, avec la fonction, par l'aiguillage des appels.
#[allow(dead_code)]
pub const COMMANDES_ECHANGES: &[&str] = &["socle_lire_echanges", "socle_repondre_echange"];

/// Les modules en option et leurs commandes : la variable `CARGO_FEATURE_*` de la fonction, puis la liste. build.rs
/// publie les commandes d'un module seulement si sa fonction est activée.
// Lue par build.rs et par les tests.
#[allow(dead_code)]
pub const MODULES: &[(&str, &[&str])] = &[
    ("CARGO_FEATURE_FICHIERS", COMMANDES_FICHIERS),
    ("CARGO_FEATURE_NOTIFICATIONS", COMMANDES_NOTIFICATIONS),
    ("CARGO_FEATURE_LIENS", COMMANDES_LIENS),
    ("CARGO_FEATURE_RACCOURCIS", COMMANDES_RACCOURCIS),
    ("CARGO_FEATURE_ECHANGES", COMMANDES_ECHANGES),
];
