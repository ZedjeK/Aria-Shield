// Prépare la compilation Tauri : icône et version dans l'exe, et une autorisation par commande. Une commande absente
// de ces listes n'est pas appelable depuis l'interface, même si le code Rust l'expose.
//
// Les commandes du socle viennent du socle lui-même (DEP_ARIA_COEUR_COMMANDES, publiée par son build.rs) : l'appli
// ne liste que les siennes.

/// Droits administrateur « en permanence » (docs/FICHE.md, décisions 0017 et 0018). Va avec, dans main.rs,
/// `fenetre::proteger_lancement();` en première ligne de `main` et `.elevee_en_permanence()` sur l'appli. L'exe ne
/// demande pas les droits : son interface tourne sans eux.
const ELEVEE_EN_PERMANENCE: bool = true;

/// Les commandes de l'appli (main.rs, `generate_handler!`). Le préfixe `socle_` est réservé à celles du socle.
const COMMANDES_APPLI: &[&str] = &[
    "etat_ancienne_version",
    "retirer_ancienne_version",
    "lire_profils",
    "enregistrer_profil",
    "importer_profils",
    "supprimer_profil",
    "choisir_profil",
    "proteger",
    "deproteger",
    "basculer_profil",
    "tester_profil",
    "etat_protection",
    "demarrer_resolveur",
    "arreter_resolveur",
    "appliquer_blocage",
    "suspendre_blocage",
    "tester_resolveur",
    "cartes_reseau",
    "mesurer_ip",
    "lire_navigateurs",
    "lire_reglages_shield",
    "enregistrer_blocage",
    "retenir_protection",
    "enregistrer_verrou",
    "appliquer_verrou",
    "etat_tor",
    "installer_tor",
    "verifier_tor",
    "mettre_a_jour_tor",
    "lancer_tor",
];

fn main() {
    let socle = std::env::var("DEP_ARIA_COEUR_COMMANDES").unwrap_or_default();
    let mut commandes: Vec<&'static str> = socle
        .split(',')
        .filter(|c| !c.is_empty())
        .map(|c| &*c.to_owned().leak())
        .collect();
    if commandes.is_empty() {
        // Un script de build signale son échec en s'arrêtant : cargo affiche le message.
        panic!("le socle (aria-coeur) n'a pas publié ses commandes");
    }
    commandes.extend_from_slice(COMMANDES_APPLI);
    let commandes = tauri_build::AppManifest::new().commands(commandes.leak());
    let attributs = tauri_build::Attributes::new().app_manifest(commandes);
    // Les bibliothèques de Windows se chargent depuis System32 : un fichier posé à côté de l'exe n'en prend pas la place.
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        // Celle-ci en entraîne une autre, que l'option ne couvre pas : elle attend que le socle ait protégé le
        // lancement d'une appli élevée (`fenetre::proteger_lancement`).
        if ELEVEE_EN_PERMANENCE {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:secur32.dll");
            println!("cargo:rustc-link-arg-bins=delayimp.lib");
        }
    }
    if let Err(erreur) = tauri_build::try_build(attributs) {
        panic!("préparation de Tauri impossible : {erreur:#}");
    }
}
