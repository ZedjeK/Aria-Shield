//! L'icône de notification et son menu, pour une appli qui sert en arrière-plan (`identite::en_fond()`).
//!
//! Le menu est une petite fenêtre aux couleurs de l'appli (étiquette « menu », vue `MenuIcone.svelte`), ouverte au
//! clic droit près de l'icône et rangée dès qu'elle perd le focus : le menu natif de Windows ne prend pas les
//! couleurs d'Aria. Le clic gauche ramène la fenêtre principale.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::identite;
use crate::presence::{self, EtatIcone, Ton};
use serde::{Deserialize, Serialize};
use tauri::image::Image;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::Color;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, Theme, WebviewUrl,
    WebviewWindowBuilder, WindowEvent,
};

use super::mise_a_jour::{self, Disponible};
use super::{Etat, FENETRE, demarrage_auto, ramener};

/// L'identifiant de l'icône de notification.
const ICONE: &str = "principale";

/// L'étiquette de la fenêtre du menu, citée par capabilities\menu.json.
pub const MENU: &str = "menu";

/// L'événement qui demande au menu de relire son état.
const RELIRE: &str = "etat-icone";

/// La largeur du menu ; sa hauteur suit son contenu (commande `taille_menu`).
const LARGEUR_MENU: f64 = 300.0;

/// Le bloc d'une ligne propre à l'appli dans le menu de l'icône.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Bloc {
    /// « Agir sans ouvrir » : le rappel de l'appli (`Appli::sur_menu`) agit ; la fenêtre reste où elle est.
    Agir,
    /// « Aller à » : la fenêtre s'ouvre sur la page de l'interface qui porte cet identifiant.
    AllerA,
}

/// Une ligne propre à l'appli dans le menu de l'icône, déclarée par `Appli::menu_icone`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntreeMenu {
    /// L'identifiant : reçu par le rappel pour « Agir », l'identifiant de la page pour « Aller à ».
    pub id: &'static str,
    /// Le texte de la ligne, en casse normale (« Ouvrir le coffre »).
    pub libelle: &'static str,
    pub bloc: Bloc,
}

impl EntreeMenu {
    /// Une ligne du bloc « Agir sans ouvrir ».
    #[must_use]
    pub const fn agir(id: &'static str, libelle: &'static str) -> Self {
        Self {
            id,
            libelle,
            bloc: Bloc::Agir,
        }
    }

    /// Une ligne du bloc « Aller à », vers la page `page` de l'interface.
    #[must_use]
    pub const fn aller_a(page: &'static str, libelle: &'static str) -> Self {
        Self {
            id: page,
            libelle,
            bloc: Bloc::AllerA,
        }
    }
}

/// Les cibles d'« Aller à » que le menu du socle montre déjà.
const CIBLES_DU_SOCLE: [&str; 2] = ["parametres", "mise-a-jour"];

/// Les lignes déclarées tiennent-elles ? Identifiant et libellé non vides, identifiant unique, et aucune cible que
/// le menu du socle montre déjà.
///
/// # Errors
/// La première ligne refusée, avec la raison.
pub fn verifier_entrees(entrees: &[EntreeMenu]) -> Result<(), String> {
    for (rang, entree) in entrees.iter().enumerate() {
        if entree.id.trim().is_empty() || entree.libelle.trim().is_empty() {
            return Err(format!(
                "menu de l'icône : ligne {} sans identifiant ou sans libellé",
                rang + 1
            ));
        }
        if entrees.iter().take(rang).any(|autre| autre.id == entree.id) {
            return Err(format!(
                "menu de l'icône : identifiant « {} » en double",
                entree.id
            ));
        }
        if entree.bloc == Bloc::AllerA && CIBLES_DU_SOCLE.contains(&entree.id) {
            return Err(format!(
                "menu de l'icône : « {} » est déjà dans le menu du socle",
                entree.id
            ));
        }
    }
    Ok(())
}

/// Ce que l'appli fait d'une ligne « Agir sans ouvrir », avec son identifiant.
pub type RappelMenu = Arc<dyn Fn(&AppHandle, &str) + Send + Sync>;

/// Les lignes propres à l'appli, leur rappel, et celles que l'appli a rendues inactives.
pub struct MenuAppli {
    entrees: &'static [EntreeMenu],
    rappel: Option<RappelMenu>,
    inactives: Mutex<Vec<String>>,
}

impl MenuAppli {
    #[must_use]
    pub fn new(entrees: &'static [EntreeMenu], rappel: Option<RappelMenu>) -> Self {
        Self {
            entrees,
            rappel,
            inactives: Mutex::new(Vec::new()),
        }
    }

    fn inactives(&self) -> Vec<String> {
        self.inactives.lock().map(|i| i.clone()).unwrap_or_default()
    }
}

/// La ligne `id`, si elle existe et qu'elle est active.
fn choisir<'a>(entrees: &'a [EntreeMenu], inactives: &[String], id: &str) -> Result<&'a EntreeMenu, String> {
    let entree = entrees
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| format!("ligne de menu inconnue : « {id} »"))?;
    if inactives.iter().any(|i| i == id) {
        return Err(format!(
            "« {} » n'est pas possible pour l'instant",
            entree.libelle
        ));
    }
    Ok(entree)
}

/// Rend une ligne propre à l'appli active ou inactive (grisée), par exemple « Ouvrir le coffre » tant que le coffre
/// ne tourne pas. Le menu se relit aussitôt. Sans effet pour un identifiant inconnu.
pub fn activer_entree(app: &AppHandle, id: &str, active: bool) {
    let Some(menu) = app.try_state::<MenuAppli>() else {
        return;
    };
    if !menu.entrees.iter().any(|e| e.id == id) {
        return;
    }
    if let Ok(mut inactives) = menu.inactives.lock() {
        inactives.retain(|i| i != id);
        if !active {
            inactives.push(id.to_owned());
        }
    }
    let _ = app.emit_to(MENU, RELIRE, ());
}

/// Ce que l'icône dit quand l'appli attend de démarrer avec Windows et que la case est décochée.
const DEMARRAGE_COUPE: &str = "ne démarrera pas avec Windows";

/// L'état montré par l'icône, partagé entre les commandes.
#[derive(Default)]
pub struct Presence {
    /// L'état que l'appli et le socle règlent par [`changer`].
    etat: Mutex<EtatIcone>,
    /// L'appli attend de démarrer avec Windows (`Appli::demarrage_attendu`).
    demarrage_attendu: bool,
    /// La case « Démarrer avec Windows », relue dans le registre, est décochée alors que l'appli l'attend.
    demarrage_coupe: AtomicBool,
}

impl Presence {
    pub fn new(demarrage_attendu: bool) -> Self {
        Self {
            demarrage_attendu,
            ..Self::default()
        }
    }

    /// L'état à montrer : celui qu'a réglé l'appli, avec l'alerte du socle s'il y a lieu.
    fn montrer(&self, etat: &EtatIcone) -> EtatIcone {
        if self.demarrage_coupe.load(Ordering::Relaxed) {
            etat.avec_attention(DEMARRAGE_COUPE)
        } else {
            etat.clone()
        }
    }

    fn lire(&self) -> EtatIcone {
        let etat = self.etat.lock().map(|etat| etat.clone()).unwrap_or_default();
        self.montrer(&etat)
    }
}

/// Relit « Démarrer avec Windows » pour une appli qui l'attend, et redessine l'icône si l'alerte change : à la
/// création de l'icône, quand la case change, et à l'ouverture du menu (une désactivation faite dans Windows).
pub(crate) fn relire_demarrage(app: &AppHandle) {
    let Some(presence) = app.try_state::<Presence>() else {
        return;
    };
    if !presence.demarrage_attendu {
        return;
    }
    let Some(partage) = app.try_state::<Etat>() else {
        return;
    };
    let coupe = !demarrage_auto::est_actif(&partage.dossier);
    if presence.demarrage_coupe.swap(coupe, Ordering::Relaxed) != coupe {
        changer(app, |_| {});
    }
}

/// Change ce que montre l'icône, puis redessine l'icône, l'infobulle et le menu. Sans effet si l'appli n'a pas
/// d'icône.
pub fn changer(app: &AppHandle, modifier: impl FnOnce(&mut EtatIcone)) {
    let Some(presence) = app.try_state::<Presence>() else {
        return;
    };
    let etat = {
        let Ok(mut etat) = presence.etat.lock() else {
            return;
        };
        modifier(&mut etat);
        presence.montrer(&etat)
    };
    if let Some(icone) = app.tray_by_id(ICONE) {
        // L'icône et l'infobulle sont de l'affichage : un échec ne doit rien arrêter.
        if let Some(image) = image(app, &etat) {
            let _ = icone.set_icon(Some(image));
        }
        let _ = icone.set_tooltip(Some(etat.infobulle(identite::nom())));
    }
    let _ = app.emit_to(MENU, RELIRE, ());
}

/// Le logo de l'appli, délavé ou non, avec sa pastille.
fn image(app: &AppHandle, etat: &EtatIcone) -> Option<Image<'static>> {
    let logo = app.default_window_icon()?;
    let rgba = presence::composer_icone(
        logo.rgba(),
        logo.width(),
        logo.height(),
        etat.delavee(),
        etat.pastille(),
    );
    Some(Image::new_owned(rgba, logo.width(), logo.height()))
}

/// Crée l'icône de notification et la fenêtre de son menu, cachée.
pub fn creer(app: &AppHandle, cache_webview: PathBuf) -> tauri::Result<()> {
    relire_demarrage(app);
    let etat = app.state::<Presence>().lire();
    let mut icone = TrayIconBuilder::with_id(ICONE)
        .tooltip(etat.infobulle(identite::nom()))
        .on_tray_icon_event(|icone, evenement| {
            if let TrayIconEvent::Click {
                button,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = evenement
            {
                match button {
                    MouseButton::Left => ramener(icone.app_handle()),
                    MouseButton::Right => ouvrir_menu(icone.app_handle(), position),
                    MouseButton::Middle => {}
                }
            }
        });
    if let Some(image) = image(app, &etat) {
        icone = icone.icon(image);
    }
    icone.build(app)?;

    let menu = WebviewWindowBuilder::new(app, MENU, WebviewUrl::default())
        .title(identite::nom())
        .inner_size(LARGEUR_MENU, 240.0)
        .resizable(false)
        .decorations(false)
        .shadow(true)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .theme(Some(Theme::Dark))
        .background_color(Color(3, 8, 18, 255))
        .data_directory(cache_webview)
        .build()?;
    let fenetre = menu.clone();
    menu.on_window_event(move |evenement| {
        // Comme un menu : un clic ailleurs le range.
        if let WindowEvent::Focused(false) = evenement {
            let _ = fenetre.hide();
        }
    });
    Ok(())
}

/// Ouvre le menu près du clic : au-dessus et à gauche, ou de l'autre côté si l'écran s'arrête là (barre des
/// tâches en haut ou à gauche).
fn ouvrir_menu(app: &AppHandle, clic: PhysicalPosition<f64>) {
    let Some(menu) = app.get_webview_window(MENU) else {
        return;
    };
    relire_demarrage(app);
    let _ = app.emit_to(MENU, RELIRE, ());
    let taille = menu.outer_size().unwrap_or_default();
    let (largeur, hauteur) = (f64::from(taille.width), f64::from(taille.height));
    let (mut x, mut y) = (clic.x - largeur, clic.y - hauteur);
    if let Ok(Some(ecran)) = app.monitor_from_point(clic.x, clic.y) {
        let zone = ecran.work_area();
        let (gauche, haut) = (f64::from(zone.position.x), f64::from(zone.position.y));
        let droite = gauche + f64::from(zone.size.width);
        let bas = haut + f64::from(zone.size.height);
        if x < gauche {
            x = clic.x;
        }
        if y < haut {
            y = clic.y;
        }
        x = x.clamp(gauche, (droite - largeur).max(gauche));
        y = y.clamp(haut, (bas - hauteur).max(haut));
    }
    let _ = menu.set_position(PhysicalPosition::new(x, y));
    let _ = menu.show();
    let _ = menu.set_focus();
}

/// Une ligne du bloc « État ».
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneMenu {
    ton: &'static str,
    texte: String,
}

/// Une ligne propre à l'appli, telle que le menu l'affiche.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneAppli {
    id: &'static str,
    libelle: &'static str,
    active: bool,
}

/// Les lignes d'un bloc, dans l'ordre de la déclaration.
fn lignes_du_bloc(entrees: &[EntreeMenu], inactives: &[String], bloc: Bloc) -> Vec<LigneAppli> {
    entrees
        .iter()
        .filter(|e| e.bloc == bloc)
        .map(|e| LigneAppli {
            id: e.id,
            libelle: e.libelle,
            active: !inactives.iter().any(|i| i == e.id),
        })
        .collect()
}

/// Ce que le menu affiche.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatMenu {
    nom: &'static str,
    lignes: Vec<LigneMenu>,
    /// Le bloc « Agir sans ouvrir » de l'appli ; vide, il n'est pas montré.
    agir: Vec<LigneAppli>,
    /// Les lignes de l'appli dans « Aller à », avant « Paramètres ».
    aller_a: Vec<LigneAppli>,
    demarrage_auto: bool,
    /// La version disponible : la ligne « Voir la mise à jour » n'apparaît qu'avec elle.
    mise_a_jour: Option<String>,
}

#[tauri::command(rename = "socle_etat_menu")]
pub fn etat_menu(
    presence: State<'_, Presence>,
    disponible: State<'_, Disponible>,
    menu: State<'_, MenuAppli>,
    partage: State<'_, Etat>,
) -> EtatMenu {
    let inactives = menu.inactives();
    let lignes = presence
        .lire()
        .lignes()
        .into_iter()
        .map(|ligne| LigneMenu {
            ton: match ligne.ton {
                Ton::Repos => "repos",
                Ton::Actif => "actif",
                Ton::Attention => "attention",
                Ton::Information => "information",
            },
            texte: ligne.texte,
        })
        .collect();
    EtatMenu {
        nom: identite::nom(),
        lignes,
        agir: lignes_du_bloc(menu.entrees, &inactives, Bloc::Agir),
        aller_a: lignes_du_bloc(menu.entrees, &inactives, Bloc::AllerA),
        demarrage_auto: demarrage_auto::est_actif(&partage.dossier),
        mise_a_jour: mise_a_jour::mise_a_jour_disponible(disponible).map(|m| m.version),
    }
}

/// Les lignes du menu qui agissent.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionMenu {
    Ouvrir,
    Parametres,
    MiseAJour,
    Quitter,
}

#[tauri::command(rename = "socle_action_menu")]
pub fn action_menu(app: AppHandle, action: ActionMenu) {
    if let Some(menu) = app.get_webview_window(MENU) {
        let _ = menu.hide();
    }
    match action {
        ActionMenu::Ouvrir => ramener(&app),
        ActionMenu::Parametres => {
            ramener(&app);
            let _ = app.emit_to(FENETRE, "aller-a", "parametres");
        }
        ActionMenu::MiseAJour => {
            mise_a_jour::montrer(&app);
        }
        ActionMenu::Quitter => app.exit(0),
    }
}

/// Une ligne propre à l'appli : « Agir sans ouvrir » appelle son rappel, « Aller à » ouvre la fenêtre sur sa page.
/// Hors du fil de l'interface : le rappel de l'appli peut prendre un moment.
#[tauri::command(async, rename = "socle_action_menu_appli")]
pub fn action_menu_appli(app: AppHandle, menu: State<'_, MenuAppli>, id: String) -> Result<(), String> {
    let entree = *choisir(menu.entrees, &menu.inactives(), &id)?;
    if let Some(fenetre) = app.get_webview_window(MENU) {
        let _ = fenetre.hide();
    }
    match entree.bloc {
        Bloc::Agir => {
            let rappel = menu.rappel.as_ref().ok_or_else(|| {
                format!(
                    "« {} » : l'appli ne dit pas quoi faire (Appli::sur_menu)",
                    entree.libelle
                )
            })?;
            rappel(&app, entree.id);
        }
        Bloc::AllerA => {
            ramener(&app);
            let _ = app.emit_to(FENETRE, "aller-a", entree.id);
        }
    }
    Ok(())
}

/// La hauteur du contenu du menu, mesurée par l'interface : la fenêtre la prend.
#[tauri::command(rename = "socle_taille_menu")]
pub fn taille_menu(app: AppHandle, hauteur: f64) -> Result<(), String> {
    let menu = app
        .get_webview_window(MENU)
        .ok_or_else(|| "fenêtre du menu introuvable".to_owned())?;
    menu.set_size(LogicalSize::new(LARGEUR_MENU, hauteur.clamp(80.0, 640.0)))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTREES: &[EntreeMenu] = &[
        EntreeMenu::agir("ouvrir-le-coffre", "Ouvrir le coffre"),
        EntreeMenu::aller_a("sauvegardes", "Sauvegardes"),
        EntreeMenu::agir("sauvegarder", "Sauvegarder maintenant"),
    ];

    #[test]
    fn des_lignes_bien_declarees_passent() {
        assert!(verifier_entrees(ENTREES).is_ok());
        assert!(verifier_entrees(&[]).is_ok());
    }

    #[test]
    fn une_ligne_vide_en_double_ou_deja_dans_le_socle_est_refusee() {
        assert!(verifier_entrees(&[EntreeMenu::agir("", "Rien")]).is_err());
        assert!(verifier_entrees(&[EntreeMenu::agir("x", " ")]).is_err());
        let double = [EntreeMenu::agir("x", "Un"), EntreeMenu::aller_a("x", "Deux")];
        assert!(verifier_entrees(&double).unwrap_err().contains("en double"));
        assert!(verifier_entrees(&[EntreeMenu::aller_a("parametres", "Réglages")]).is_err());
        // Une action peut porter un nom de page du socle : elle ne l'ouvre pas.
        assert!(verifier_entrees(&[EntreeMenu::agir("parametres", "Régler")]).is_ok());
    }

    #[test]
    fn les_blocs_gardent_l_ordre_et_l_etat_actif() {
        let inactives = vec!["sauvegarder".to_owned()];
        let agir = lignes_du_bloc(ENTREES, &inactives, Bloc::Agir);
        assert_eq!(
            agir,
            vec![
                LigneAppli {
                    id: "ouvrir-le-coffre",
                    libelle: "Ouvrir le coffre",
                    active: true
                },
                LigneAppli {
                    id: "sauvegarder",
                    libelle: "Sauvegarder maintenant",
                    active: false
                },
            ]
        );
        let aller = lignes_du_bloc(ENTREES, &inactives, Bloc::AllerA);
        assert_eq!(aller.len(), 1);
    }

    #[test]
    fn une_ligne_inconnue_ou_inactive_ne_fait_rien() {
        assert_eq!(choisir(ENTREES, &[], "sauvegardes").unwrap().bloc, Bloc::AllerA);
        assert!(choisir(ENTREES, &[], "inconnue").is_err());
        let inactives = vec!["ouvrir-le-coffre".to_owned()];
        let refus = choisir(ENTREES, &inactives, "ouvrir-le-coffre").unwrap_err();
        assert!(refus.contains("Ouvrir le coffre"), "{refus}");
    }
}
