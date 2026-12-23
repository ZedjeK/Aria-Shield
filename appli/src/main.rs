//! Aria Shield : l'exe Windows. Le socle (crate aria-coeur, fonction `fenetre`) prépare le dossier de données,
//! propose l'installation, ouvre la fenêtre Tauri et tient tout le contrat ; l'appli lui donne son identité et ses
//! propres commandes, listées dans build.rs.

// Pas de console derrière la fenêtre, sauf en débogage.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(test)]
mod alea;
mod ancienne;
mod bascule;
mod blocage;
mod commandes;
mod coupe_circuit;
mod profils;
mod protection;
mod reprise;
mod reprise_profils;
mod resolveur;
mod secours;
mod suivi;
mod systeme;
mod tor;
mod tunnel;
mod verifications;

use std::path::PathBuf;

use tauri::Manager;

use aria_coeur::canal::OperationPermanente;
use aria_coeur::droits::DllLivree;
use aria_coeur::fenetre::icone::EntreeMenu;
use aria_coeur::fenetre::{self, Appli};
use aria_coeur::identite::Identite;

/// La promesse de l'appli, en une phrase.
// Laissée sur une ligne quelle que soit sa longueur : init.ps1 y écrit une promesse de 200 caractères au plus, et
// rustfmt couperait la ligne au-delà de la largeur fixée par rustfmt.toml (issue #57).
#[rustfmt::skip]
const PROMESSE: &str = "Naviguer discrètement en un clic : un résolveur DNS à toi, un VPN avec kill switch et Tor Browser, dans une seule appli.";

/// Ce que l'appli dit d'elle-même, rempli par init.ps1.
const IDENTITE: Identite = Identite {
    nom: "Shield",
    promesse: PROMESSE,
    // La version de `[workspace.package]` dans Cargo.toml : celle de l'appli, pas celle du socle.
    version: env!("CARGO_PKG_VERSION"),
    en_fond: true,
};

/// Les lignes de l'appli dans le menu de l'icône de notification (appli en arrière-plan). À adapter : « Agir sans
/// ouvrir » (`EntreeMenu::agir`, fait par `Appli::sur_menu`) et « Aller à » (`EntreeMenu::aller_a`, une page de
/// l'interface). Voir socle/LISEZ-MOI.md du modèle, « Icône de notification : état et menu ».
const MENU_ICONE: &[EntreeMenu] = &[
    EntreeMenu::agir(suivi::MENU_ACTIVER, "Activer la protection"),
    EntreeMenu::agir(suivi::MENU_DESACTIVER, "Désactiver la protection"),
    EntreeMenu::agir(suivi::MENU_PAUSE, "Suspendre le blocage 10 min"),
    EntreeMenu::aller_a("accueil", "Accueil"),
    EntreeMenu::aller_a("resolveur", "Résolveur DNS"),
    EntreeMenu::aller_a("vpn", "VPN"),
    EntreeMenu::aller_a("tests", "Tests"),
];

/// La liste fermée de ce que le processus élevé sait faire (docs/FICHE.md, « Opérations du processus élevé »).
const OPERATIONS: &[(&str, OperationPermanente)] = &[
    (ancienne::OPERATION, ancienne::retirer_eleve),
    (protection::ACTIVER, protection::activer_eleve),
    (protection::ARRETER, protection::arreter_eleve),
    (protection::BASCULER, protection::basculer_eleve),
    (protection::TESTER, protection::tester_eleve),
    (protection::LIRE_ETAT, protection::lire_etat_eleve),
    (
        protection::DEMARRER_RESOLVEUR,
        protection::demarrer_resolveur_eleve,
    ),
    (protection::ARRETER_RESOLVEUR, protection::arreter_resolveur_eleve),
    (protection::REGLER_BLOCAGE, protection::regler_blocage_eleve),
    (protection::SUSPENDRE_BLOCAGE, protection::suspendre_blocage_eleve),
    (protection::TESTER_RESOLVEUR, protection::tester_resolveur_eleve),
    (protection::REGLER_VERROU, protection::regler_verrou_eleve),
];

/// La bibliothèque du pilote WireGuard, livrée à côté de l'exe (décision 0020) : build.ps1 la pose.
const BIBLIOTHEQUES: &[DllLivree] = &[DllLivree {
    nom: tunnel::wgnt::NOM_DLL,
    sha256: tunnel::wgnt::EMPREINTE,
}];

/// Ce que le socle ne peut pas savoir avant de ranger les fichiers de la 0.12.
const AVERTISSEMENT_ANCIENNE: &str = "Ne relance plus la version 0.12 : elle réécrirait tes réglages à son ancien \
     format. Quitte-la avant de ranger.";

// L'état de l'icône de notification, lui, vient de l'appli : à chaque changement de son métier (un service démarre,
// s'arrête, demande attention), elle appelle `fenetre::icone::changer`. Sans cet appel, l'icône reste délavée sur
// « Rien d'actif », même quand l'appli travaille.

fn main() {
    // En première ligne : les bibliothèques de Windows se chargent depuis System32 (décision 0017).
    fenetre::proteger_lancement();
    // La sortie de secours passe avant tout le reste, instance unique comprise.
    if std::env::args().any(|a| a == secours::ARGUMENT) {
        secours::deverrouiller();
        return;
    }
    let mut appli = Appli::new(
        tauri::generate_context!(),
        tauri::generate_handler![
            commandes::etat_ancienne_version,
            commandes::retirer_ancienne_version,
            commandes::lire_profils,
            commandes::enregistrer_profil,
            commandes::importer_profils,
            commandes::supprimer_profil,
            commandes::choisir_profil,
            commandes::proteger,
            commandes::deproteger,
            commandes::basculer_profil,
            commandes::tester_profil,
            commandes::etat_protection,
            commandes::demarrer_resolveur,
            commandes::arreter_resolveur,
            commandes::appliquer_blocage,
            commandes::suspendre_blocage,
            commandes::tester_resolveur,
            commandes::cartes_reseau,
            commandes::mesurer_ip,
            commandes::lire_navigateurs,
            commandes::lire_reglages_shield,
            commandes::enregistrer_blocage,
            commandes::retenir_protection,
            commandes::enregistrer_verrou,
            commandes::appliquer_verrou,
            commandes::etat_tor,
            commandes::installer_tor,
            commandes::verifier_tor,
            commandes::mettre_a_jour_tor,
            commandes::lancer_tor
        ],
    )
    .menu_icone(MENU_ICONE)
    .sur_menu(commandes::geste_du_menu)
    .preparer(|constructeur| {
        constructeur
            .manage(suivi::Suivi::default())
            .manage(commandes::TorOccupe::default())
    })
    .empecher_mise_a_jour(|app| {
        app.try_state::<suivi::Suivi>()
            .is_some_and(|s| s.protege())
            .then(|| "désactive d'abord la protection : la mise à jour la couperait".to_owned())
    })
    // Les couloirs du fond : de 11 à 26 paquets, comme la 0.12 (un élément en vaut 2,2 ; docs/FICHE.md).
    .fond_par_defaut(5, 12)
    // Installée dans Program Files ; l'interface tourne sans droits (docs/FICHE.md). Les opérations du métier
    // s'ajoutent à la liste.
    .elevee_en_permanence()
    .dll_livrees(BIBLIOTHEQUES)
    .operations_permanentes(OPERATIONS, Some(protection::a_l_arret))
    // La photo du DNS d'origine part avec le programme : le DNS revient avant.
    .a_la_desinstallation("La protection et le DNS", commandes::retirer_la_protection)
    .ancienne_version(ancienne::restes())
    .avertir_ancienne_version(AVERTISSEMENT_ANCIENNE)
    // Les réglages de l'appli nomment des domaines : le diagnostic ne les recopie pas.
    .diagnostic_sans_reglages_propres();
    // La 0.12 gardait ses données dans le même dossier : la reprise se fait sur place.
    if let Some(profil) = std::env::var_os("USERPROFILE") {
        appli = appli
            .reprendre(PathBuf::from(profil).join(".Aria-Shield"), reprise::reprendre)
            .reprendre_sans(&[reprise::DOSSIER_TOR]);
    }
    fenetre::lancer(IDENTITE, appli);
}
