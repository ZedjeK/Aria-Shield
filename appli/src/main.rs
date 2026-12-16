//! Aria Shield : l'exe Windows. Le socle (crate aria-coeur, fonction `fenetre`) prépare le dossier de données,
//! propose l'installation, ouvre la fenêtre Tauri et tient tout le contrat ; l'appli lui donne son identité et ses
//! propres commandes, listées dans build.rs.

// Pas de console derrière la fenêtre, sauf en débogage.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commandes;
mod disque;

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
const MENU_ICONE: &[EntreeMenu] = &[EntreeMenu::aller_a("accueil", "Accueil")];

// L'état de l'icône de notification, lui, vient de l'appli : à chaque changement de son métier (un service démarre,
// s'arrête, demande attention), elle appelle `fenetre::icone::changer`. Sans cet appel, l'icône reste délavée sur
// « Rien d'actif », même quand l'appli travaille.

fn main() {
    // En première ligne : les bibliothèques de Windows se chargent depuis System32 (décision 0017).
    fenetre::proteger_lancement();
    fenetre::lancer(
        IDENTITE,
        Appli::new(
            tauri::generate_context!(),
            tauri::generate_handler![commandes::mesurer_disque, commandes::essayer_tache_longue],
        )
        .menu_icone(MENU_ICONE)
        // Installée dans Program Files ; l'interface tourne sans droits (docs/FICHE.md). Les opérations du processus
        // élevé arrivent avec le métier.
        .elevee_en_permanence(),
    );
}
