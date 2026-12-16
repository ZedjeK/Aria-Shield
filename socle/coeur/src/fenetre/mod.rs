//! La fenêtre du socle : le lancement de l'appli (dossier de données, WebView2, proposition d'installation), la
//! fenêtre principale, l'icône de notification, les mises à jour et la désinstallation, et les commandes que
//! l'interface du socle appelle.
//!
//! L'appli n'écrit que son métier : elle donne son identité, son contexte Tauri et ses propres commandes à
//! [`lancer`], qui fait le reste.
//!
//! ```ignore
//! fn main() {
//!     aria_coeur::fenetre::lancer(
//!         IDENTITE,
//!         Appli::new(tauri::generate_context!(), tauri::generate_handler![commandes::mesurer_disque]),
//!     );
//! }
//! ```

mod commandes;
pub mod demarrage_auto;
pub mod desinstallation;
#[cfg(feature = "droits")]
pub mod droits;
#[cfg(feature = "echanges")]
pub mod echanges;
pub mod erreur_fatale;
#[cfg(feature = "fichiers")]
pub mod fichiers;
pub mod icone;
pub mod installation;
#[cfg(feature = "liens")]
pub mod liens;
mod liste;
pub mod mise_a_jour;
#[cfg(feature = "notifications")]
pub mod notifications;
pub mod raccourci;
#[cfg(feature = "raccourcis")]
pub mod raccourcis;
pub mod taches;
#[cfg(windows)]
mod webview2;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use tauri::ipc::Invoke;
use tauri::window::Color;
use tauri::{
    AppHandle, Builder, Context, Emitter, Manager, RunEvent, Theme, WebviewUrl, WebviewWindowBuilder,
    WindowEvent, Wry,
};

use crate::identite::{self, Identite};
use crate::installation::Lancement;
use crate::{Dossier, demarrage, journal, reprise};

pub use liste::COMMANDES;

/// L'étiquette de la fenêtre principale, citée par les capacités de l'appli et du socle.
pub const FENETRE: &str = "principale";

/// Ce que les commandes partagent. L'appli le lit dans ses propres commandes par `State<'_, Etat>`.
pub struct Etat {
    pub dossier: Dossier,
    /// Contrat : WebView2 range ses données dans le dossier de l'appli, jamais dans %LOCALAPPDATA%.
    pub cache_webview: PathBuf,
    /// Ce lancement propose l'installation : « Annuler » ne doit rien changer.
    pub installation_proposee: bool,
    /// Désinstallée, `programme\` reste à supprimer à la fermeture (voir `desinstallation::a_la_sortie`).
    pub desinstallee: AtomicBool,
    /// L'utilisateur a demandé d'effacer aussi ses données : fait à la fermeture, par la copie de fin.
    pub effacer_donnees: AtomicBool,
    /// Ce que l'ancienne version a laissé, déclaré par l'appli (`Appli::ancienne_version`).
    pub ancienne: Option<crate::ancienne_version::Restes>,
    /// Ce que l'appli veut dire avant de la ranger (`Appli::avertir_ancienne_version`).
    pub avertissement_ancienne: Option<String>,
    /// Les dossiers que l'effacement des données garde (`Appli::garder_a_l_effacement`).
    pub garder_a_l_effacement: &'static [(&'static str, &'static str)],
    /// L'interface de la fenêtre principale s'est montée (commande `interface_montee`) : sans elle, la fenêtre est
    /// vide, et la surveillance le dit.
    pub interface_montee: AtomicBool,
    /// Les erreurs de l'interface déjà notées au journal pendant ce lancement (`erreur_interface`), bornées.
    pub erreurs_interface: AtomicU32,
}

/// Le gestionnaire des commandes de l'appli, tel que `tauri::generate_handler!` le rend.
type Commandes = Box<dyn Fn(Invoke<Wry>) -> bool + Send + Sync + 'static>;

/// Ce que l'appli ajoute au constructeur Tauri (son état, un greffon).
type Preparation = Box<dyn FnOnce(Builder<Wry>) -> Builder<Wry>>;

/// La reprise des données d'une ancienne version : l'ancien dossier, et ce qui en reprend les données.
type Reprise = (PathBuf, Box<dyn FnOnce(&Path, &Dossier, &mut reprise::Bilan)>);

/// Ce que l'appli apporte au socle : son contexte Tauri, ses commandes et, au besoin, ses ajouts au constructeur.
pub struct Appli {
    contexte: Context<Wry>,
    commandes: Commandes,
    preparation: Option<Preparation>,
    reprise: Option<Reprise>,
    menu_icone: &'static [icone::EntreeMenu],
    sur_menu: Option<icone::RappelMenu>,
    ancienne: Option<crate::ancienne_version::Restes>,
    avertissement_ancienne: Option<String>,
    fond_par_defaut: Option<(i64, i64)>,
    garder_a_l_effacement: &'static [(&'static str, &'static str)],
    garder_selon: Option<crate::desinstallation::GardeSelon>,
    empechement: Option<mise_a_jour::Empechement>,
    demarrage_attendu: bool,
    reglages_prives: bool,
    #[cfg(feature = "fichiers")]
    types_fichiers: &'static [crate::fichiers::TypeFichier],
    #[cfg(feature = "fichiers")]
    fichiers_recents: bool,
    #[cfg(feature = "raccourcis")]
    raccourcis: &'static [crate::raccourcis::RaccourciDeclare],
    #[cfg(feature = "raccourcis")]
    sur_raccourci: Option<raccourcis::Rappel>,
    #[cfg(feature = "liens")]
    liens: &'static [&'static str],
    #[cfg(feature = "droits")]
    operations_elevees: &'static [(&'static str, droits::Operation)],
    #[cfg(feature = "droits")]
    operations_permanentes: &'static [(&'static str, crate::canal::OperationPermanente)],
    #[cfg(feature = "droits")]
    a_l_arret_eleve: Option<fn()>,
    #[cfg(feature = "droits")]
    elevee: bool,
    #[cfg(feature = "echanges")]
    echanges: (u16, &'static [crate::echanges::Echange]),
}

impl Appli {
    /// `contexte` : `tauri::generate_context!()` ; `commandes` : `tauri::generate_handler![...]` des seules
    /// commandes de l'appli. Elles s'autorisent dans son build.rs et ses capacités, comme avant.
    pub fn new(
        contexte: Context<Wry>,
        commandes: impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self {
            contexte,
            commandes: Box::new(commandes),
            preparation: None,
            reprise: None,
            menu_icone: &[],
            sur_menu: None,
            ancienne: None,
            avertissement_ancienne: None,
            fond_par_defaut: None,
            garder_a_l_effacement: &[],
            garder_selon: None,
            empechement: None,
            demarrage_attendu: false,
            reglages_prives: false,
            #[cfg(feature = "fichiers")]
            types_fichiers: &[],
            #[cfg(feature = "fichiers")]
            fichiers_recents: false,
            #[cfg(feature = "raccourcis")]
            raccourcis: &[],
            #[cfg(feature = "raccourcis")]
            sur_raccourci: None,
            #[cfg(feature = "liens")]
            liens: &[],
            #[cfg(feature = "droits")]
            operations_elevees: &[],
            #[cfg(feature = "droits")]
            operations_permanentes: &[],
            #[cfg(feature = "droits")]
            a_l_arret_eleve: None,
            #[cfg(feature = "droits")]
            elevee: false,
            #[cfg(feature = "echanges")]
            echanges: (0, &[]),
        }
    }

    /// Ce que l'appli propose aux autres applis Aria (fonction `echanges`), sur `127.0.0.1:<port>` (son port de
    /// `docs/PORTS.md` ; un port libre s'il est pris). Une action passe par l'accord de l'utilisateur.
    #[cfg(feature = "echanges")]
    #[must_use]
    pub fn echanges(mut self, port: u16, echanges: &'static [crate::echanges::Echange]) -> Self {
        self.echanges = (port, echanges);
        self
    }

    /// Les opérations qui exigent les droits administrateur (fonction `droits`), chacune lancée seule par
    /// [`droits::executer_eleve`], avec l'accord de Windows. La fiche projet les nomme une par une.
    #[cfg(feature = "droits")]
    #[must_use]
    pub fn operations_elevees(mut self, operations: &'static [(&'static str, droits::Operation)]) -> Self {
        self.operations_elevees = operations;
        self
    }

    /// Les opérations du processus élevé qui vit avec l'interface (décision 0018), demandées par
    /// [`droits::demander_eleve`]. Chacune doit rester sans danger quel que soit le demandeur : un programme qui
    /// s'injecte dans l'interface parle en son nom. `a_l_arret` est joué quand l'interface ferme ou disparaît.
    /// Réservé à une appli [`Appli::elevee_en_permanence`].
    #[cfg(feature = "droits")]
    #[must_use]
    pub fn operations_permanentes(
        mut self,
        operations: &'static [(&'static str, crate::canal::OperationPermanente)],
        a_l_arret: Option<fn()>,
    ) -> Self {
        self.operations_permanentes = operations;
        self.a_l_arret_eleve = a_l_arret;
        self
    }
    /// Les sites dont l'appli ouvre des pages dans le navigateur (fonction `liens`) : des hôtes seuls
    /// (`"huggingface.co"`), en HTTPS, ceux que la fiche annonce dans « Connexions sortantes ». Un sous-domaine se
    /// déclare à part. Un hôte mal formé arrête le lancement avec son explication.
    #[cfg(feature = "liens")]
    #[must_use]
    pub fn liens(mut self, hotes: &'static [&'static str]) -> Self {
        self.liens = hotes;
        self
    }

    /// Les raccourcis clavier globaux de l'appli (fonction `raccourcis`) : modifiables et désactivables dans les
    /// Paramètres. Un appui envoie l'événement `raccourci` à la fenêtre et appelle [`Appli::sur_raccourci`].
    #[cfg(feature = "raccourcis")]
    #[must_use]
    pub fn raccourcis(mut self, raccourcis: &'static [crate::raccourcis::RaccourciDeclare]) -> Self {
        self.raccourcis = raccourcis;
        self
    }

    /// Ce que l'appli fait d'un raccourci, côté Rust (avec son identifiant), même fenêtre cachée.
    #[cfg(feature = "raccourcis")]
    #[must_use]
    pub fn sur_raccourci(mut self, rappel: impl Fn(&AppHandle, &str) + Send + Sync + 'static) -> Self {
        self.sur_raccourci = Some(std::sync::Arc::new(rappel));
        self
    }

    /// Les types de fichiers que l'appli sait ouvrir (fonction `fichiers`) : proposés dans les Paramètres, associés
    /// seulement si l'utilisateur coche la case, retirés à la désinstallation.
    #[cfg(feature = "fichiers")]
    #[must_use]
    pub fn types_de_fichiers(mut self, types: &'static [crate::fichiers::TypeFichier]) -> Self {
        self.types_fichiers = types;
        self
    }

    /// L'appli garde la liste des derniers fichiers ouverts (fonction `fichiers`) : `recents.json` du dossier de
    /// données, 20 par défaut, réglable dans les Paramètres (10, 20 ou 50). Elle y met un fichier après l'avoir ouvert
    /// (`noterRecent` dans l'interface, `fichiers::noter_fichier_recent` en Rust) ; le dialogue « Fichiers récents » du
    /// socle les liste et les rouvre. Sans cet appel, aucune liste n'est tenue.
    #[cfg(feature = "fichiers")]
    #[must_use]
    pub fn fichiers_recents(mut self) -> Self {
        self.fichiers_recents = true;
        self
    }

    /// Ajoute au constructeur Tauri ce que l'appli gère elle-même : son état (`.manage`), un greffon.
    ///
    /// Elle n'est pas jouée pendant la proposition d'installation, ni par `--quitter` : rien de l'appli ne démarre avant
    /// l'accord.
    #[must_use]
    pub fn preparer(mut self, preparation: impl FnOnce(Builder<Wry>) -> Builder<Wry> + 'static) -> Self {
        self.preparation = Some(Box::new(preparation));
        self
    }

    /// Reprend une fois les données d'une ancienne version de l'appli, rangées dans `ancien` (voir
    /// [`reprise::une_fois`]) : au premier lancement de l'appli installée, avant sa fenêtre.
    #[must_use]
    pub fn reprendre(
        mut self,
        ancien: impl Into<PathBuf>,
        reprendre: impl FnOnce(&Path, &Dossier, &mut reprise::Bilan) + 'static,
    ) -> Self {
        self.reprise = Some((ancien.into(), Box::new(reprendre)));
        self
    }

    /// Les lignes propres à l'appli dans le menu de l'icône (appli en arrière-plan) : « Agir sans ouvrir »
    /// ([`icone::EntreeMenu::agir`], fait par [`Appli::sur_menu`]) et « Aller à » ([`icone::EntreeMenu::aller_a`],
    /// une page de l'interface). [`icone::activer_entree`] grise une ligne tant qu'elle n'est pas possible.
    #[must_use]
    pub fn menu_icone(mut self, entrees: &'static [icone::EntreeMenu]) -> Self {
        self.menu_icone = entrees;
        self
    }

    /// Ce que l'appli fait d'une ligne « Agir sans ouvrir », côté Rust (avec son identifiant), fenêtre cachée ou
    /// non.
    #[must_use]
    pub fn sur_menu(mut self, rappel: impl Fn(&AppHandle, &str) + Send + Sync + 'static) -> Self {
        self.sur_menu = Some(std::sync::Arc::new(rappel));
        self
    }

    /// Ce que l'ancienne version a laissé (son exe, ses fichiers, ses dossiers ailleurs, ses entrées de démarrage
    /// sous un autre nom), à déclarer avec [`Appli::reprendre`] : une fois la reprise faite, les Paramètres
    /// proposent de le ranger dans `sauvegardes\ancienne-version-<date>\` (voir [`crate::ancienne_version`]).
    #[must_use]
    pub fn ancienne_version(mut self, restes: crate::ancienne_version::Restes) -> Self {
        self.ancienne = Some(restes);
        self
    }

    /// Une phrase de l'appli, montrée avant de ranger l'ancienne version : ce que le socle ne peut pas savoir
    /// (« L'ancienne version ne se lancera plus. »). Sans effet sans [`Appli::ancienne_version`].
    #[must_use]
    pub fn avertir_ancienne_version(mut self, phrase: impl Into<String>) -> Self {
        self.avertissement_ancienne = Some(phrase.into());
        self
    }

    /// L'appli rend un service qui doit reprendre à l'ouverture de session (un coffre que joignent les téléphones) :
    /// tant que « Démarrer avec Windows » est décoché, son icône le signale en orange, « ne démarrera pas avec
    /// Windows », dans l'infobulle et le bloc « État » du menu. Sans effet pour une appli qui ne sert pas en
    /// arrière-plan. Sans cet appel, rien n'est signalé : le démarrage avec Windows reste un simple choix.
    #[must_use]
    pub fn demarrage_attendu(mut self) -> Self {
        self.demarrage_attendu = true;
        self
    }

    /// Les réglages propres de l'appli (clé `appli`) sont privés : le diagnostic n'en donne que les noms, et masque les
    /// lignes du journal qui en citent les valeurs. Sans cet appel, il les recopie.
    #[must_use]
    pub fn diagnostic_sans_reglages_propres(mut self) -> Self {
        self.reglages_prives = true;
        self
    }

    /// Le nombre d'éléments du fond animé par passage, au premier lancement (la fiche le dit) : de `minimum` à
    /// `maximum`, entre 1 et 12. L'utilisateur le change ensuite dans les Paramètres ; ses réglages enregistrés ne
    /// bougent pas. Sans cet appel, de 2 à 5.
    #[must_use]
    pub fn fond_par_defaut(mut self, minimum: i64, maximum: i64) -> Self {
        self.fond_par_defaut = Some((minimum, maximum));
        self
    }

    /// L'appli a besoin des droits administrateur en permanence (décisions 0017 et 0018). Son programme, ses mises à
    /// jour et la version gardée vont alors dans `Program Files\Aria-<Nom>`, que seuls les administrateurs modifient.
    /// Son interface tourne sans droits ; ce qui les exige est fait par le processus élevé
    /// ([`Appli::operations_permanentes`]). Elle ne se lance pas si ce dossier est modifiable sans droits, ni si
    /// `main` ne commence pas par [`proteger_lancement`].
    #[cfg(feature = "droits")]
    #[must_use]
    pub fn elevee_en_permanence(mut self) -> Self {
        self.elevee = true;
        self
    }

    /// Les dossiers du dossier de données que « Supprimer aussi mes données » garde à la désinstallation, avec ce
    /// qu'ils contiennent, pour le dialogue (`("models", "les modèles de la version 0.27, 26 Go")`) : une ancienne
    /// version reprise sur place, des fichiers lourds partagés. Des noms seuls, à la racine ; ni `cache` ni
    /// `programme`. Sans cet appel, tout le dossier s'efface.
    #[must_use]
    pub fn garder_a_l_effacement(mut self, gardes: &'static [(&'static str, &'static str)]) -> Self {
        self.garder_a_l_effacement = gardes;
        self
    }

    /// Des dossiers à garder que l'appli calcule d'après ce qu'elle contient (un dossier de modèles choisi dans ses
    /// réglages) : leur nom à la racine du dossier de données et ce qu'ils contiennent. Ils s'ajoutent à ceux de
    /// [`Appli::garder_a_l_effacement`]. La fonction est relue à l'ouverture du dialogue, à la désinstallation et au
    /// moment d'effacer. Une erreur dit pourquoi rien ne doit être effacé : le dialogue la montre, et la case reste
    /// décochée.
    #[must_use]
    pub fn garder_selon(mut self, selon: crate::desinstallation::GardeSelon) -> Self {
        self.garder_selon = Some(selon);
        self
    }

    /// Empêche la mise à jour intégrée tant que l'appli est occupée (une partie, un calcul, un banc d'essai).
    /// `occupee` rend `Some(raison)` quand la mise à jour doit attendre, `None` sinon ; le dialogue de mise à jour
    /// montre « mise à jour impossible pour l'instant : » suivi de la raison, telle quelle. Elle est demandée avant
    /// le téléchargement, puis de nouveau juste avant de remplacer l'exe. Sans elle, la mise à jour s'installe dès
    /// que l'utilisateur la demande.
    #[must_use]
    pub fn empecher_mise_a_jour(
        mut self,
        occupee: impl Fn(&AppHandle) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.empechement = Some(Box::new(occupee));
        self
    }
}

/// Lance l'appli et ne rend la main qu'à sa fermeture. Une erreur de démarrage est montrée dans une boîte de
/// dialogue de Windows, et l'exe s'arrête avec le code 1.
pub fn lancer(identite: Identite, appli: Appli) {
    let resultat = identite::definir(identite).and_then(|()| demarrer(appli));
    if let Err(message) = resultat {
        erreur_fatale::afficher(&message);
        std::process::exit(1);
    }
}

/// Une appli élevée ne prend pas ses réglages de WebView2 dans l'environnement : un programme sans droits peut y
/// poser un autre moteur d'affichage ou des options, qui tourneraient alors avec les droits administrateur.
#[cfg(feature = "droits")]
#[allow(unsafe_code)]
fn oublier_reglages_webview2() {
    for (nom, _) in std::env::vars_os() {
        if nom_de_webview2(&nom.to_string_lossy()) {
            // SAFETY : sous Windows, l'environnement se lit et s'écrit sans risque entre fils ; l'appel a lieu avant
            // la fenêtre.
            unsafe { std::env::remove_var(&nom) };
        }
    }
}

#[cfg(all(windows, feature = "droits"))]
fn refuser_les_redirections() -> std::io::Result<()> {
    crate::reserve::windows::refuser_les_redirections()
}

#[cfg(all(not(windows), feature = "droits"))]
fn refuser_les_redirections() -> std::io::Result<()> {
    Ok(())
}

#[cfg(all(windows, feature = "droits"))]
fn charger_depuis_windows() -> std::io::Result<()> {
    crate::reserve::windows::charger_depuis_windows()
}

#[cfg(all(not(windows), feature = "droits"))]
fn charger_depuis_windows() -> std::io::Result<()> {
    Ok(())
}

/// Ce qu'a donné [`proteger_lancement`] ; rien si l'appli ne l'a pas appelée.
#[cfg(feature = "droits")]
static LANCEMENT_PROTEGE: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();

/// Les bibliothèques de Windows se chargent depuis `System32`, jamais du dossier de l'exe. Pour une appli élevée en
/// permanence : la toute première ligne de `main`, avant `tauri::generate_context!()`, qui charge déjà l'icône de
/// l'exe. Sans elle, [`lancer`] refuse de démarrer.
#[cfg(feature = "droits")]
pub fn proteger_lancement() {
    LANCEMENT_PROTEGE.get_or_init(|| {
        charger_depuis_windows()
            .map_err(|e| format!("Windows n'a pas protégé le chargement de ses bibliothèques : {e}"))
    });
}

#[cfg(feature = "droits")]
fn lancement_protege(fait: Option<&Result<(), String>>) -> Result<(), String> {
    fait.cloned().unwrap_or_else(|| {
        Err(
            "une appli élevée en permanence commence par « fenetre::proteger_lancement() », en première ligne de \
             main (décision 0017)"
                .to_owned(),
        )
    })
}

#[cfg(feature = "droits")]
fn nom_de_webview2(nom: &str) -> bool {
    nom.to_ascii_uppercase().starts_with("WEBVIEW2_")
}

/// Le dossier d'une appli élevée : son programme dans `Program Files\Aria-<Nom>`.
#[cfg(all(windows, feature = "droits"))]
fn reserver(dossier: Dossier) -> Result<Dossier, String> {
    let programmes = crate::reserve::windows::programmes()
        .map_err(|e| format!("le dossier des programmes de Windows est introuvable : {e}"))?;
    // Le nom de l'exe, sans extension : « Aria-Nom ».
    Ok(dossier.avec_programme_reserve(programmes.join(identite::nom_exe())))
}

#[cfg(all(not(windows), feature = "droits"))]
fn reserver(dossier: Dossier) -> Result<Dossier, String> {
    Ok(dossier)
}

/// Contrôle du lancement d'une appli élevée (décision 0017) : le dossier et chaque fichier livré ne sont modifiables
/// que par les administrateurs. Rien à dire pour une autre appli.
#[cfg(all(windows, feature = "droits"))]
pub(crate) fn non_reservee(dossier: &Dossier) -> Option<String> {
    let programme = dossier.reserve()?;
    let livres = crate::installation::lire_liste(programme)
        .ok()
        .flatten()
        .unwrap_or_else(|| vec![crate::installation::nom_exe()]);
    // Avant la première installation, aucun de ces fichiers n'existe : le dossier seul se juge. Toute autre erreur
    // de lecture reste un refus.
    let presents = livres.iter().map(|nom| programme.join(nom)).filter(
        |c| !matches!(std::fs::symlink_metadata(c), Err(e) if e.kind() == std::io::ErrorKind::NotFound),
    );
    std::iter::once(programme.to_path_buf())
        .chain(presents)
        .find_map(
            |chemin| match crate::reserve::windows::pourquoi_non_reserve(&chemin) {
                Ok(raison) => raison,
                Err(e) => Some(format!("« {} » : droits illisibles ({e})", chemin.display())),
            },
        )
        .map(|raison| {
            format!("l'appli ne se lance pas : un programme sans droits pourrait la remplacer. {raison}")
        })
}

#[cfg(not(all(windows, feature = "droits")))]
pub(crate) fn non_reservee(_dossier: &Dossier) -> Option<String> {
    None
}

/// L'exe en cours est-il celui du programme installé ?
#[cfg(feature = "droits")]
fn installe_ici(dossier: &Dossier) -> bool {
    std::env::current_exe().is_ok_and(|exe| {
        crate::installation::place_de(&exe, &dossier.programme()) == crate::installation::Place::Installee
    })
}
fn demarrer(appli: Appli) -> Result<(), String> {
    let noms_gardes: Vec<&str> = appli.garder_a_l_effacement.iter().map(|(nom, _)| *nom).collect();
    crate::desinstallation::verifier_gardes(&noms_gardes)?;
    // Avant toute lecture des réglages : des réglages neufs prennent le fond choisi par l'appli.
    // Avant la copie de fin, qui efface : elle relit le calcul de l'appli comme la fenêtre.
    if let Some(selon) = appli.garder_selon {
        crate::desinstallation::definir_garde_selon(selon);
    }
    if let Some((minimum, maximum)) = appli.fond_par_defaut {
        crate::reglages::definir_fond_par_defaut(minimum, maximum)?;
    }
    let dossier = Dossier::du_profil().map_err(|e| e.to_string())?;
    #[cfg(feature = "droits")]
    let mut sans_protection = None;
    #[cfg(feature = "droits")]
    // En développement (compilé avec les assertions de débogage), une appli élevée tourne sans droits, comme les
    // autres : elle n'a ni manifeste ni dossier réservé.
    let dossier = if appli.elevee && !cfg!(debug_assertions) {
        lancement_protege(LANCEMENT_PROTEGE.get())?;
        // L'interface tourne sans droits (décision 0018), mais elle parle au processus élevé : son moteur d'affichage
        // ne se choisit pas dans l'environnement.
        oublier_reglages_webview2();
        // Avec les droits (processus élevé, copie élevée) : avant toute écriture dans le dossier de données.
        if installation::est_eleve() {
            sans_protection = refuser_les_redirections().err();
        }
        reserver(dossier)?
    } else {
        dossier
    };
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    // Copie de l'exe qui finit une désinstallation : ni fenêtre ni Tauri ; elle vide programme\ et s'arrête.
    if let Some(processus) = crate::desinstallation::processus_a_attendre(&arguments) {
        let effacer = crate::desinstallation::effacer_demande(&arguments);
        desinstallation::finir(&dossier, processus, effacer, appli.garder_a_l_effacement);
        return Ok(());
    }
    // Copie élevée pour une seule opération : ni fenêtre, ni Tauri, ni journal ; elle répond et s'arrête.
    #[cfg(feature = "droits")]
    {
        droits::retenir_permanentes(!appli.operations_permanentes.is_empty());
        // Le processus élevé qui vit avec l'interface : ni fenêtre, ni Tauri, ni journal.
        if let Some(demande) = crate::canal::processus_demande(&arguments) {
            // Hors développement, seul l'exe d'un dossier que les administrateurs modifient travaille élevé.
            // Et c'est cet exe-ci qui doit y être : lancé du zip ou du profil, il ne travaille pas.
            let reserve = appli.elevee && non_reservee(&dossier).is_none() && installe_ici(&dossier);
            let code = match demande {
                Ok(sid) if reserve || cfg!(debug_assertions) => droits::executer_processus_eleve(
                    &sid,
                    appli.operations_permanentes,
                    appli.a_l_arret_eleve,
                ),
                _ => 2,
            };
            std::process::exit(code);
        }
        droits::retenir(appli.operations_elevees);
        if let Some(lancement) = crate::droits::lancement(&arguments, identite::dossier_donnees()) {
            std::process::exit(droits::executer_dans_la_copie(lancement));
        }
        droits::prendre_empreinte();
    }
    dossier.preparer().map_err(|e| e.to_string())?;
    // Une panique est notée au journal ; dans l'exe (`panic = "abort"`), une boîte de Windows la dit avant l'arrêt,
    // au lieu d'une fermeture sans un mot.
    crate::plantage::noter(dossier.clone(), |ligne| {
        if cfg!(panic = "abort") {
            erreur_fatale::plantage(ligne);
        }
    });
    // Restes d'un remplacement précédent, maintenant que l'ancienne version est arrêtée.
    crate::installation::nettoyer(&dossier.programme());
    // La copie qui a fini une désinstallation précédente : elle ne pouvait pas se supprimer elle-même.
    crate::desinstallation::nettoyer_aide(&dossier.cache());
    // Sans WebView2, la fenêtre ne peut pas s'afficher : l'appli le dit et propose la page de Microsoft.
    if !webview2_present() {
        journal::consigner(&dossier, "lancement", WEBVIEW2_ABSENT);
        erreur_fatale::webview2_absent();
        std::process::exit(1);
    }
    // Lancé à l'ouverture de session : l'icône seule, la fenêtre reste rangée jusqu'à ce qu'on l'ouvre.
    let silencieux = identite::en_fond() && demarrage::est_silencieux(&arguments);
    // `--quitter` : l'instance unique transmet la demande à l'appli ouverte ; sans elle, ce lancement s'arrête dans
    // `setup`, sans fenêtre, sans installation ni reprise.
    let quitter = demarrage::quitter_demande(&arguments);
    // D'où vient l'exe (décision 0008) : installée, zip décompressé à installer, aperçu du zip, ou compilé à la main.
    let exe = std::env::current_exe().map_err(|e| format!("l'exe de l'appli est introuvable : {e}"))?;
    let temporaire = std::env::temp_dir();
    let proposer = match crate::installation::lancement(&exe, &dossier, Some(&temporaire)) {
        Lancement::ADecompresser => {
            journal::consigner(&dossier, "lancement", DEPUIS_L_APERCU);
            erreur_fatale::decompresser_d_abord();
            return Ok(());
        }
        Lancement::AInstaller => !silencieux && !quitter,
        Lancement::Installee if quitter => false,
        Lancement::Installee => {
            if let Some(raison) = non_reservee(&dossier) {
                journal::consigner(&dossier, "lancement", &raison);
                return Err(raison);
            }
            // « Démarrer avec Windows » coché depuis le zip, ou par l'ancienne version : Windows lancerait l'autre exe.
            demarrage_auto::suivre(&dossier, &exe);
            false
        }
        Lancement::Developpement => false,
    };
    // Pendant la proposition d'installation, rien ne s'écrit au journal : « Annuler » ne doit rien changer, et celui
    // d'une ancienne version peut être d'un autre format.
    if !proposer && !quitter {
        journal::consigner(
            &dossier,
            "lancement",
            &format!(
                "{} {} (socle {})",
                identite::nom(),
                identite::version(),
                identite::VERSION_SOCLE
            ),
        );
        #[cfg(feature = "droits")]
        if let Some(e) = sans_protection {
            journal::consigner(
                &dossier,
                "lancement",
                &format!("ce Windows ne sait pas refuser les jonctions posées sans droits : {e}"),
            );
        }
    }
    let cache_webview = dossier.cache_webview();
    let Appli {
        contexte,
        commandes,
        preparation,
        reprise: a_reprendre,
        menu_icone,
        sur_menu,
        ancienne,
        avertissement_ancienne,
        fond_par_defaut: _,
        garder_a_l_effacement,
        garder_selon: _,
        empechement,
        demarrage_attendu,
        reglages_prives,
        #[cfg(feature = "fichiers")]
        types_fichiers,
        #[cfg(feature = "fichiers")]
        fichiers_recents,
        #[cfg(feature = "raccourcis")]
            raccourcis: raccourcis_declares,
        #[cfg(feature = "raccourcis")]
        sur_raccourci,
        #[cfg(feature = "liens")]
            liens: hotes_liens,
        #[cfg(feature = "droits")]
            operations_elevees: _,
        #[cfg(feature = "droits")]
            operations_permanentes: _,
        #[cfg(feature = "droits")]
            a_l_arret_eleve: _,
        #[cfg(feature = "droits")]
            elevee: _,
        #[cfg(feature = "echanges")]
            echanges: (port_echanges, echanges_proposes),
    } = appli;
    // Une ligne du menu de l'icône mal déclarée se voit dès le premier lancement, pas au premier clic.
    icone::verifier_entrees(menu_icone)?;
    #[cfg(feature = "liens")]
    crate::liens::verifier_hotes(hotes_liens)?;
    let mut constructeur = Builder::default()
        // Toujours le premier greffon : relancer l'exe ramène la fenêtre existante au lieu d'en ouvrir une autre.
        // Un second lancement silencieux (ouverture de session) ne fait pas surgir la fenêtre.
        .plugin(tauri_plugin_single_instance::init(|app, arguments, _dossier| {
            // `--quitter` : l'appli se ferme comme par « Quitter ».
            if demarrage::quitter_demande(arguments.iter().skip(1)) {
                let etat = app.state::<Etat>();
                if !etat.installation_proposee {
                    journal::consigner(&etat.dossier, "arrêt", "fermeture demandée par --quitter");
                }
                app.exit(0);
                return;
            }
            if !demarrage::est_silencieux(arguments.iter().skip(1)) {
                ramener(app);
            }
            #[cfg(feature = "fichiers")]
            fichiers::a_la_relance(app, &arguments);
        }))
        .manage(Etat {
            dossier,
            cache_webview,
            installation_proposee: proposer,
            desinstallee: AtomicBool::new(false),
            effacer_donnees: AtomicBool::new(false),
            ancienne,
            avertissement_ancienne,
            garder_a_l_effacement,
            interface_montee: AtomicBool::new(false),
            erreurs_interface: AtomicU32::new(0),
        })
        .manage(icone::Presence::new(demarrage_attendu))
        .manage(icone::MenuAppli::new(menu_icone, sur_menu))
        .manage(taches::Taches::default())
        .manage(commandes::ReglagesPrives(reglages_prives))
        .manage(mise_a_jour::Disponible::default())
        .manage(mise_a_jour::Occupation::new(empechement));
    #[cfg(feature = "droits")]
    {
        constructeur = constructeur.manage(droits::ProcessusEleve::default());
    }
    // Chaque fenêtre, du socle ou de l'appli, reçoit les réglages de WebView2 du socle (SmartScreen coupé).
    #[cfg(windows)]
    {
        constructeur = constructeur.plugin(webview2::greffon());
    }
    #[cfg(feature = "fichiers")]
    {
        constructeur = constructeur.manage(fichiers::Fichiers::new(
            types_fichiers,
            &arguments,
            fichiers_recents,
        ));
    }
    #[cfg(feature = "raccourcis")]
    {
        constructeur = constructeur.manage(raccourcis::Raccourcis::new(raccourcis_declares, sur_raccourci));
    }
    #[cfg(feature = "liens")]
    {
        constructeur = constructeur.manage(liens::Liens::new(hotes_liens));
    }
    #[cfg(feature = "echanges")]
    {
        constructeur = constructeur.manage(echanges::Echanges::new(port_echanges, echanges_proposes));
    }
    // La préparation de l'appli (moteurs, reprise de secrets, écritures) attend l'accord d'installer : l'appli
    // installée se relance, et la joue alors.
    if let Some(preparation) = preparation.filter(|_| !proposer && !quitter) {
        constructeur = preparation(constructeur);
    }
    let du_socle = commandes_du_socle();
    let modules = commandes_des_modules();
    let app = constructeur
        // Un appel va au socle si sa commande est dans COMMANDES, à un module activé si elle est dans sa liste,
        // sinon à l'appli.
        .invoke_handler(move |appel: Invoke<Wry>| {
            let commande = appel.message.command();
            if COMMANDES.contains(&commande) {
                return du_socle(appel);
            }
            match modules.iter().find(|(liste, _)| liste.contains(&commande)) {
                Some((_, module)) => module(appel),
                None => commandes(appel),
            }
        })
        .setup(move |app| {
            autoriser(app.handle())?;
            // Ce lancement est la seule instance : il n'y a rien à fermer.
            if quitter {
                let dossier = &app.state::<Etat>().dossier;
                journal::consigner(dossier, "arrêt", "--quitter : aucune appli ouverte à fermer");
                app.handle().exit(0);
                return Ok(());
            }
            if proposer {
                installation::ouvrir_fenetre(app.handle())?;
            } else {
                ouvrir_principale(app.handle(), !silencieux)?;
                #[cfg(all(windows, feature = "droits"))]
                if silencieux && droits::a_des_permanentes() {
                    droits::rejoindre_le_processus(app.handle());
                }
                #[cfg(feature = "raccourcis")]
                raccourcis::appliquer(app.handle());
                #[cfg(feature = "echanges")]
                echanges::demarrer(app.handle());
            }
            Ok(())
        })
        .build(contexte)
        .map_err(|e| format!("l'interface n'a pas pu démarrer : {e}"))?;
    // La reprise se fait dans l'appli installée, pas pendant la proposition d'installation, et seulement ici : le
    // greffon d'instance unique agit pendant `build`, et un second lancement s'y arrête avant de reprendre à son tour
    // les mêmes données.
    if let Some((ancien, reprendre)) = a_reprendre.filter(|_| !proposer && !quitter) {
        let dossier = app.state::<Etat>().dossier.clone();
        if let Err(e) = reprise::une_fois(&dossier, &ancien, reprendre) {
            journal::consigner(
                &dossier,
                "reprise",
                &format!("reportée au prochain lancement : {e}"),
            );
            // Lancée à l'ouverture de session, l'appli ne coupe pas la session par une boîte de dialogue.
            if !silencieux {
                erreur_fatale::avertir(&format!(
                    "{} n'a pas pu reprendre les données de l'ancienne version : {e}\n\n\
                     L'appli s'ouvre sans elles. Ferme ce qui utilise l'ancien dossier, puis relance l'appli : la \
                     reprise sera retentée.",
                    identite::nom()
                ));
            }
        }
    }
    app.run(|app, evenement| {
        if let RunEvent::Exit = evenement {
            let etat = app.state::<Etat>();
            if !etat.installation_proposee {
                journal::consigner(&etat.dossier, "arrêt", "appli fermée");
            }
            #[cfg(feature = "echanges")]
            echanges::arreter(app);
            desinstallation::a_la_sortie(&etat);
        }
    });
    Ok(())
}

/// Les commandes du socle, aiguillées par leur nom. La liste suit `COMMANDES` (voir le test).
fn commandes_du_socle() -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        commandes::identite,
        commandes::lire_reglages,
        commandes::enregistrer_reglages,
        commandes::lire_journal,
        commandes::quitter,
        commandes::diagnostic,
        demarrage_auto::lire_demarrage_auto,
        demarrage_auto::regler_demarrage_auto,
        icone::etat_menu,
        icone::action_menu,
        icone::action_menu_appli,
        icone::taille_menu,
        installation::infos_installation,
        installation::installer,
        installation::refuser_installation,
        mise_a_jour::mise_a_jour_disponible,
        mise_a_jour::chercher_mise_a_jour,
        mise_a_jour::voir_notes,
        mise_a_jour::installer_mise_a_jour,
        desinstallation::desinstaller,
        desinstallation::fermer_apres_desinstallation,
        commandes::gardes,
        commandes::lister_sauvegardes,
        commandes::restaurer_sauvegarde,
        commandes::comparer_sauvegarde,
        commandes::bilan_reprise,
        commandes::fenetre_affichee,
        commandes::interface_montee,
        commandes::erreur_interface,
        commandes::apercu_ancienne_version,
        commandes::ranger_ancienne_version,
        commandes::ancienne_version_proposee,
        taches::annuler_tache,
    ]
}

/// Les commandes des modules activés, avec leur liste.
type Module = (&'static [&'static str], Commandes);

fn commandes_des_modules() -> Vec<Module> {
    vec![
        #[cfg(feature = "fichiers")]
        (liste::COMMANDES_FICHIERS, Box::new(fichiers::commandes())),
        #[cfg(feature = "notifications")]
        (
            liste::COMMANDES_NOTIFICATIONS,
            Box::new(notifications::commandes()),
        ),
        #[cfg(feature = "liens")]
        (liste::COMMANDES_LIENS, Box::new(liens::commandes())),
        #[cfg(feature = "raccourcis")]
        (liste::COMMANDES_RACCOURCIS, Box::new(raccourcis::commandes())),
        #[cfg(feature = "echanges")]
        (liste::COMMANDES_ECHANGES, Box::new(echanges::commandes())),
    ]
}

/// La capacité du module « Fichiers et dossiers », ajoutée seulement avec sa fonction.
#[cfg_attr(not(feature = "fichiers"), allow(dead_code))]
const CAPACITE_FICHIERS: &str = include_str!("capacite-fichiers.json");

/// La capacité du module « Notifications », ajoutée seulement avec sa fonction.
#[cfg_attr(not(feature = "notifications"), allow(dead_code))]
const CAPACITE_NOTIFICATIONS: &str = include_str!("capacite-notifications.json");

/// La capacité du module « Liens », ajoutée seulement avec sa fonction.
#[cfg_attr(not(feature = "liens"), allow(dead_code))]
const CAPACITE_LIENS: &str = include_str!("capacite-liens.json");

/// La capacité du module « Raccourcis clavier globaux », ajoutée seulement avec sa fonction.
#[cfg_attr(not(feature = "raccourcis"), allow(dead_code))]
const CAPACITE_RACCOURCIS: &str = include_str!("capacite-raccourcis.json");

/// La capacité du module « Échanges entre applis », ajoutée seulement avec sa fonction.
#[cfg_attr(not(feature = "echanges"), allow(dead_code))]
const CAPACITE_ECHANGES: &str = include_str!("capacite-echanges.json");

/// Chaque module, sa liste de commandes et sa capacité (pour les tests).
#[cfg(test)]
const MODULES_ET_CAPACITES: [(&[&str], &str); 5] = [
    (liste::COMMANDES_FICHIERS, CAPACITE_FICHIERS),
    (liste::COMMANDES_NOTIFICATIONS, CAPACITE_NOTIFICATIONS),
    (liste::COMMANDES_LIENS, CAPACITE_LIENS),
    (liste::COMMANDES_RACCOURCIS, CAPACITE_RACCOURCIS),
    (liste::COMMANDES_ECHANGES, CAPACITE_ECHANGES),
];

/// Les capacités des fenêtres du socle : la fenêtre principale (commandes du socle, barre de titre), la proposition
/// d'installation et le menu de l'icône. Ajoutées au lancement, à côté de celles de l'appli (`capabilities\`), qui
/// n'autorisent que ses propres commandes.
const CAPACITES: [&str; 3] = [
    include_str!("capacite-principale.json"),
    include_str!("capacite-installation.json"),
    include_str!("capacite-menu.json"),
];

fn autoriser(app: &AppHandle) -> tauri::Result<()> {
    for capacite in CAPACITES {
        app.add_capability(capacite)?;
    }
    #[cfg(feature = "fichiers")]
    app.add_capability(CAPACITE_FICHIERS)?;
    #[cfg(feature = "notifications")]
    app.add_capability(CAPACITE_NOTIFICATIONS)?;
    #[cfg(feature = "liens")]
    app.add_capability(CAPACITE_LIENS)?;
    #[cfg(feature = "raccourcis")]
    app.add_capability(CAPACITE_RACCOURCIS)?;
    #[cfg(feature = "echanges")]
    app.add_capability(CAPACITE_ECHANGES)?;
    Ok(())
}

/// La ligne du journal quand l'exe est lancé depuis l'aperçu du zip.
const DEPUIS_L_APERCU: &str = "lancé depuis l'aperçu du zip : décompresser d'abord";

/// La ligne du journal quand WebView2 manque.
const WEBVIEW2_ABSENT: &str = "WebView2 absent : l'appli ne peut pas s'ouvrir";

/// WebView2 est-il installé ? Par la méthode que documente Microsoft, `GetAvailableCoreWebView2BrowserVersionString`
/// (appelée par `tauri::webview_version`) : sans moteur, pas de version.
fn webview2_present() -> bool {
    tauri::webview_version().is_ok_and(|version| !version.trim().is_empty())
}

/// Ouvre la fenêtre de l'appli et, pour une appli qui sert en arrière-plan, son icône de notification.
///
/// # Errors
/// La fenêtre ou l'icône n'ont pas pu être créées.
pub fn ouvrir_principale(app: &AppHandle, visible: bool) -> tauri::Result<()> {
    let cache_webview = app.state::<Etat>().cache_webview.clone();
    let fenetre = WebviewWindowBuilder::new(app, FENETRE, WebviewUrl::default())
        .title(identite::nom())
        .inner_size(1100.0, 740.0)
        .min_inner_size(900.0, 600.0)
        .center()
        // Sans cadre de Windows : la barre de titre est celle de l'interface (BarreTitre.svelte).
        .decorations(false)
        .visible(visible)
        .theme(Some(Theme::Dark))
        // La couleur du fond de l'appli : pas d'éclair blanc avant le premier affichage.
        .background_color(Color(3, 8, 18, 255))
        .data_directory(cache_webview.clone())
        .build()?;
    surveiller_interface(app);
    #[cfg(feature = "fichiers")]
    fichiers::suivre_depots(&fenetre);
    // Réduite ou rendue à sa taille : l'interface le sait, WebView2 ne le lui dit pas (`document.hidden` reste faux).
    let suivie = fenetre.clone();
    fenetre.on_window_event(move |evenement| {
        if let WindowEvent::Resized(_) = evenement {
            signaler_visibilite(&suivie);
        }
    });
    if identite::en_fond() {
        icone::creer(app, cache_webview)?;
        // Fermer la fenêtre ne suffit pas à arrêter l'appli : elle reste dans son icône.
        let rangee = fenetre.clone();
        fenetre.on_window_event(move |evenement| {
            if let WindowEvent::CloseRequested { api, .. } = evenement {
                api.prevent_close();
                let _ = rangee.hide();
                signaler_visibilite(&rangee);
            }
        });
    }
    // Une requête vers GitHub, seulement si le réglage le permet ; aucune installation sans accord.
    let dossier = app.state::<Etat>().dossier.clone();
    mise_a_jour::chercher_au_lancement(app, &dossier);
    Ok(())
}

/// Ramène au premier plan la fenêtre ouverte (celle de l'appli, ou la proposition d'installation), même réduite
/// ou cachée.
pub fn ramener(app: &AppHandle) {
    let fenetre = app
        .get_webview_window(FENETRE)
        .or_else(|| app.get_webview_window(installation::FENETRE_INSTALLATION));
    if let Some(fenetre) = fenetre {
        // Chaque étape est indépendante : si l'une échoue, les autres ramènent quand même la fenêtre.
        let _ = fenetre.unminimize();
        let _ = fenetre.show();
        let _ = fenetre.set_focus();
        signaler_visibilite(&fenetre);
    }
}

/// Le temps laissé à l'interface de la fenêtre principale pour se monter, même sur un PC lent qui prépare WebView2 au
/// premier lancement.
const DELAI_INTERFACE: std::time::Duration = std::time::Duration::from_secs(30);

/// Une fenêtre vide ne se voit ni dans les tests ni dans la CI : une bibliothèque qui échoue au chargement (Aria
/// Pilote : `freezePrototype` et une dépendance qui écrit sur un prototype) arrête toute l'interface, sans erreur côté
/// Rust. Si l'interface ne s'est pas annoncée (`interface_montee`) après [`DELAI_INTERFACE`], une ligne « plantage »
/// va au journal et une boîte de Windows le dit ; l'appli continue de tourner.
fn surveiller_interface(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(DELAI_INTERFACE);
        let etat = app.state::<Etat>();
        if etat.interface_montee.load(Ordering::SeqCst) {
            return;
        }
        let ligne = format!(
            "l'interface ne s'est pas chargée en {} s : la fenêtre est restée vide",
            DELAI_INTERFACE.as_secs()
        );
        journal::consigner(&etat.dossier, crate::plantage::GENRE, &ligne);
        erreur_fatale::afficher(&format!(
            "Sa fenêtre est restée vide : {ligne}. Le journal le note (journal.json, dans {}). Ferme l'appli et \
             relance-la ; si ça recommence, signale-le avec ce fichier.",
            etat.dossier.racine().display()
        ));
    });
}

/// L'événement qui dit à l'interface si la fenêtre principale est affichée, ni réduite ni rangée dans l'icône : le
/// fond animé, et tout ce qui travaille pour l'affichage, s'y met en pause (contrat, « Sobriété »). WebView2 garde
/// `document.hidden` à faux quand la fenêtre est réduite : la pause ne peut pas compter sur lui.
pub const VISIBILITE: &str = "visibilite";

/// La fenêtre est-elle affichée ? Ni cachée, ni réduite ; une lecture qui échoue la compte affichée.
pub(crate) fn affichee(fenetre: &tauri::WebviewWindow) -> bool {
    fenetre.is_visible().unwrap_or(true) && !fenetre.is_minimized().unwrap_or(false)
}

/// Dit à la fenêtre principale si elle est affichée (événement [`VISIBILITE`]).
fn signaler_visibilite(fenetre: &tauri::WebviewWindow) {
    let _ = fenetre.emit_to(FENETRE, VISIBILITE, affichee(fenetre));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les commandes de `generate_handler!`, lues dans ce fichier.
    fn commandes_du_gestionnaire() -> Vec<String> {
        let source = include_str!("mod.rs");
        // La liste du gestionnaire, pas l'exemple de la documentation : celle de `commandes_du_socle`.
        let fonction = source.find("fn commandes_du_socle").unwrap();
        let marque = "generate_handler![";
        let debut = fonction + source[fonction..].find(marque).unwrap() + marque.len();
        let fin = debut + source[debut..].find(']').unwrap();
        source[debut..fin]
            .split(',')
            .filter_map(|c| c.trim().rsplit("::").next())
            .filter(|c| !c.is_empty())
            .map(str::to_owned)
            .collect()
    }

    #[cfg(feature = "droits")]
    #[test]
    fn une_appli_elevee_ne_prend_pas_webview2_dans_l_environnement() {
        for nom in [
            "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
            "WebView2_Additional_Browser_Arguments",
        ] {
            assert!(nom_de_webview2(nom), "{nom}");
        }
        for nom in ["PATH", "WEBVIEW2", "ARIA_WEBVIEW2_X"] {
            assert!(!nom_de_webview2(nom), "{nom}");
        }
    }

    #[cfg(all(windows, feature = "droits"))]
    #[test]
    fn une_appli_elevee_ne_demarre_pas_sans_protection() {
        assert!(super::lancement_protege(None).is_err());
        assert!(super::lancement_protege(Some(&Err("refus".to_owned()))).is_err());
        assert!(super::lancement_protege(Some(&Ok(()))).is_ok());
    }

    #[cfg(all(windows, feature = "droits"))]
    #[test]
    fn une_appli_elevee_refuse_un_dossier_modifiable_sans_droits() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        assert_eq!(
            non_reservee(&dossier),
            None,
            "une appli ordinaire n'est pas concernée"
        );
        let programme = temp.path().join("programme");
        std::fs::create_dir_all(&programme).unwrap();
        let raison = non_reservee(&dossier.avec_programme_reserve(programme)).unwrap();
        assert!(raison.starts_with("l'appli ne se lance pas"), "{raison}");
    }

    #[cfg(all(windows, feature = "droits"))]
    #[test]
    fn une_appli_elevee_accepte_un_dossier_reserve_encore_vide() {
        // Avant la première installation, ni liste ni exe : `Program Files` lui-même, réservé et sans eux.
        let programmes = crate::reserve::windows::programmes().unwrap();
        let dossier = Dossier::a("donnees").avec_programme_reserve(programmes);
        assert_eq!(non_reservee(&dossier), None);
    }

    #[test]
    fn le_gestionnaire_suit_la_liste() {
        let mut gestionnaire: Vec<String> = commandes_du_gestionnaire()
            .iter()
            .map(|c| format!("socle_{c}"))
            .collect();
        let mut liste: Vec<String> = COMMANDES.iter().map(|c| (*c).to_owned()).collect();
        gestionnaire.sort();
        liste.sort();
        assert_eq!(gestionnaire, liste);
    }

    /// Les commandes du socle, lues dans ses sources : le nom que voit l'interface (`rename`), et la fonction Rust.
    fn commandes_des_sources() -> Vec<(Option<String>, String)> {
        let dossier = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("fenetre");
        let mut trouvees = Vec::new();
        for fichier in std::fs::read_dir(dossier).unwrap() {
            let source = std::fs::read_to_string(fichier.unwrap().path()).unwrap();
            let mut attente: Option<Option<String>> = None;
            // Une ligne qui commence par l'attribut : ni un commentaire, ni ce test.
            for ligne in source.lines().map(str::trim) {
                if ligne.starts_with("#[tauri::command") {
                    let nom = ligne
                        .split("rename = \"")
                        .nth(1)
                        .and_then(|r| r.split('"').next());
                    attente = Some(nom.map(str::to_owned));
                } else if let Some(reste) = ligne.split("fn ").nth(1).filter(|_| !ligne.starts_with("//"))
                    && let Some(nom) = attente.take()
                {
                    trouvees.push((nom, reste.split('(').next().unwrap().to_owned()));
                }
            }
        }
        trouvees
    }

    /// Le socle répond avant l'appli : une commande du socle qui porterait le nom d'une commande d'appli la masquerait
    /// sans rien dire (issue #218). Le préfixe « socle_ » lui est réservé.
    #[test]
    fn chaque_commande_du_socle_porte_son_prefixe() {
        let mut vues = Vec::new();
        for (nom, fonction) in commandes_des_sources() {
            assert_eq!(
                nom,
                Some(format!("socle_{fonction}")),
                "#[tauri::command] de {fonction}"
            );
            vues.push(format!("socle_{fonction}"));
        }
        let mut liste: Vec<String> = COMMANDES
            .iter()
            .chain(liste::MODULES.iter().flat_map(|(_, commandes)| commandes.iter()))
            .map(|c| (*c).to_owned())
            .collect();
        vues.sort();
        liste.sort();
        assert_eq!(vues, liste);
    }

    /// Les commandes citées par une capacité, hors `core:`.
    fn citees(capacite: &str) -> Vec<String> {
        let json: serde_json::Value = serde_json::from_str(capacite).unwrap();
        json["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap())
            .filter(|p| !p.starts_with("core:"))
            .map(|p| p.strip_prefix("allow-").unwrap().replace('-', "_"))
            .collect()
    }

    #[test]
    fn les_capacites_ne_citent_que_des_commandes_du_socle() {
        for capacite in CAPACITES {
            for commande in citees(capacite) {
                assert!(COMMANDES.contains(&commande.as_str()), "{commande}");
            }
        }
    }

    #[test]
    fn chaque_module_a_sa_capacite_complete() {
        assert_eq!(MODULES_ET_CAPACITES.len(), liste::MODULES.len());
        for (commandes, capacite) in MODULES_ET_CAPACITES {
            let mut vues = citees(capacite);
            let mut attendues: Vec<String> = commandes.iter().map(|c| (*c).to_owned()).collect();
            vues.sort();
            attendues.sort();
            assert_eq!(vues, attendues);
        }
        // Aucune commande d'un module dans la liste toujours publiée, ni dans deux modules.
        let mut vues = std::collections::HashSet::new();
        for (_, commandes) in liste::MODULES {
            for commande in *commandes {
                assert!(!COMMANDES.contains(commande), "{commande}");
                assert!(vues.insert(*commande), "{commande}");
            }
        }
    }

    #[test]
    fn les_capacites_se_lisent() {
        for capacite in CAPACITES
            .iter()
            .chain(MODULES_ET_CAPACITES.iter().map(|(_, c)| c))
        {
            assert!(
                capacite
                    .parse::<tauri::utils::acl::capability::CapabilityFile>()
                    .is_ok()
            );
        }
    }
}
