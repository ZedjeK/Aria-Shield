//! La proposition d'installation (fenêtre « installation », vue `Installation.svelte`) : montrée au lancement d'un
//! exe hors de `programme\` (zip décompressé), avant la fenêtre de l'appli. « Installer » range l'appli dans le
//! dossier de données et la relance de là ; « Annuler » ou la croix ferment l'appli (décision 0008).

use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(feature = "droits")]
use serde_json::Value;

use crate::Dossier;
use crate::installation::{self, Chemins};
use crate::{identite, journal};
use serde::Serialize;
use tauri::window::Color;
use tauri::{AppHandle, Manager, State, Theme, WebviewUrl, WebviewWindowBuilder};

use super::{Etat, erreur_fatale, raccourci};

/// L'étiquette de la fenêtre, citée par capabilities\installation.json.
pub const FENETRE_INSTALLATION: &str = "installation";

/// Ouvre la proposition d'installation.
pub fn ouvrir_fenetre(app: &AppHandle) -> tauri::Result<()> {
    let cache_webview = app.state::<Etat>().cache_webview.clone();
    WebviewWindowBuilder::new(app, FENETRE_INSTALLATION, WebviewUrl::default())
        .title(format!("Installer {}", identite::nom()))
        .inner_size(620.0, 560.0)
        .resizable(false)
        .maximizable(false)
        .center()
        .theme(Some(Theme::Dark))
        .background_color(Color(3, 8, 18, 255))
        .data_directory(cache_webview)
        .build()?;
    Ok(())
}

/// Ce que la fenêtre affiche.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfosInstallation {
    nom: &'static str,
    version: &'static str,
    dossier: String,
    /// `dossier` est réservé aux administrateurs (appli élevée en permanence, décision 0017).
    reservee: bool,
    version_installee: Option<String>,
    /// Pour une version que le socle n'a pas installée : le dossier où elle sera mise de côté, entière.
    mise_de_cote: Option<String>,
    /// Le raccourci du Bureau ; `None` si le Bureau est introuvable.
    raccourci: Option<String>,
    /// Ce qui est déjà à la place du raccourci : rien, un raccourci vers l'appli, ou vers un autre programme.
    raccourci_existant: raccourci::Existant,
}

/// L'exe installé et l'exe en cours : un raccourci vers l'un des deux est celui de l'appli.
fn exes_de_l_appli(etat: &Etat) -> Vec<PathBuf> {
    let mut exes = vec![etat.dossier.programme().join(installation::nom_exe())];
    exes.extend(std::env::current_exe().ok());
    exes
}

#[tauri::command(rename = "socle_infos_installation")]
pub fn infos_installation(app: AppHandle, etat: State<'_, Etat>) -> InfosInstallation {
    let programme = etat.dossier.programme();
    let lien = raccourci::chemin(&app);
    let exes = exes_de_l_appli(&etat);
    let exes: Vec<&Path> = exes.iter().map(PathBuf::as_path).collect();
    InfosInstallation {
        nom: identite::nom(),
        version: identite::version(),
        dossier: programme.display().to_string(),
        reservee: etat.dossier.reserve().is_some(),
        version_installee: installation::version_installee(&programme),
        mise_de_cote: Chemins::du_dossier(&etat.dossier)
            .a_mettre_de_cote()
            .map(|c| c.display().to_string()),
        raccourci_existant: lien
            .as_deref()
            .map_or(raccourci::Existant::Absent, |l| raccourci::existant(l, &exes)),
        raccourci: lien.map(|c| c.display().to_string()),
    }
}

/// L'appli tourne-t-elle avec les droits administrateur ?
#[cfg(feature = "droits")]
pub(super) fn est_eleve() -> bool {
    systeme::est_eleve()
}

/// Installe, puis relance l'appli depuis `programme\` et arrête ce lancement. En cas d'échec, rien n'a changé et
/// le message dit pourquoi.
// Sur un fil à part : la copie ne fige pas la fenêtre.
#[tauri::command(async, rename = "socle_installer")]
pub fn installer(app: AppHandle, etat: State<'_, Etat>, raccourci: bool) -> Result<(), String> {
    // Contrat : un exe élevé ne se lance pas depuis un dossier qu'un programme sans droits peut modifier. Une
    // appli lancée normalement n'a pas besoin des droits administrateur pour se ranger dans le dossier de données.
    // Une appli élevée en permanence (décision 0017) fait l'inverse : elle s'installe avec les droits, dans
    // `Program Files`.
    let reservee = etat.dossier.reserve().is_some();
    if !reservee && systeme::est_eleve() {
        return Err(
            "L'appli tourne avec les droits administrateur : l'installation se fait sans eux. Ferme-la et \
                    relance l'exe d'un simple double-clic."
                .to_owned(),
        );
    }
    let exe = std::env::current_exe().map_err(|e| format!("L'exe de l'appli est introuvable : {e}"))?;
    let (installe, de_cote) = if reservee && !systeme::est_eleve() {
        demander_a_la_copie(&etat.dossier)?
    } else {
        ranger(&etat.dossier, &exe)?
    };
    let mut bilan = format!(
        "version {} installée dans {}",
        identite::version(),
        etat.dossier.programme().display()
    );
    if let Some(de_cote) = &de_cote {
        bilan.push_str(&format!(
            ", ancienne version gardée entière dans {}",
            de_cote.display()
        ));
    }
    if raccourci {
        let exes = exes_de_l_appli(&etat);
        let exes: Vec<&Path> = exes.iter().map(PathBuf::as_path).collect();
        let lien = raccourci::chemin(&app);
        let existait = lien
            .as_deref()
            .is_some_and(|l| raccourci::existant(l, &exes) == raccourci::Existant::ANous);
        match lien.map(|lien| raccourci::creer_ou_mettre_a_jour(&lien, &installe, &exes)) {
            Some(Ok(())) if existait => bilan.push_str(", raccourci du Bureau mis à jour"),
            Some(Ok(())) => bilan.push_str(", raccourci du Bureau créé"),
            Some(Err(e)) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                bilan.push_str(", raccourci du Bureau laissé tel quel (il pointe vers un autre programme)");
            }
            Some(Err(e)) => {
                bilan.push_str(", raccourci non créé");
                erreur_fatale::avertir(&format!(
                    "L'appli est installée, mais le raccourci du Bureau n'a pas pu être créé : {e}"
                ));
            }
            None => bilan.push_str(", raccourci non créé (Bureau introuvable)"),
        }
    }
    journal::consigner(&etat.dossier, "installation", &bilan);
    relancer(&app, &installe)
}

/// Range l'exe et ses fichiers dans `programme\` ; pour une appli élevée, dans `Program Files`, contrôlé avant et
/// après. Rend l'exe installé et, s'il y en avait une, l'ancienne version mise de côté.
fn ranger(dossier: &Dossier, exe: &Path) -> Result<(PathBuf, Option<PathBuf>), String> {
    let reservee = dossier.reserve().is_some();
    if reservee {
        std::fs::create_dir_all(dossier.programme())
            .map_err(|e| format!("Le dossier du programme n'a pas pu être créé : {e}"))?;
        if let Some(raison) = super::non_reservee(dossier) {
            return Err(raison);
        }
    }
    let chemins = Chemins::du_dossier(dossier);
    let de_cote = chemins.a_mettre_de_cote();
    let installe = installation::installer(exe, &chemins).map_err(|e| e.0)?;
    if let Some(raison) = super::non_reservee(dossier) {
        return Err(raison);
    }
    Ok((installe, de_cote))
}

/// L'installation d'une appli élevée dont l'interface n'a pas les droits : une copie élevée de l'exe range, après
/// l'accord de Windows. Le raccourci, le journal et la relance restent à l'interface.
#[cfg(feature = "droits")]
fn demander_a_la_copie(dossier: &Dossier) -> Result<(PathBuf, Option<PathBuf>), String> {
    let reponse = super::droits::lancer_la_copie(dossier, super::droits::INSTALLER, &Value::Null)?;
    let chemin = |nom: &str| reponse.get(nom).and_then(Value::as_str).map(PathBuf::from);
    let installe = chemin("installe").ok_or_else(|| "réponse illisible de l'installation".to_owned())?;
    Ok((installe, chemin("de_cote")))
}

#[cfg(not(feature = "droits"))]
fn demander_a_la_copie(_dossier: &Dossier) -> Result<(PathBuf, Option<PathBuf>), String> {
    Err("Cette appli s'installe avec les droits administrateur : relance l'exe et accepte la demande de Windows.".to_owned())
}

/// Dans la copie élevée : range l'appli dans son dossier réservé. La demande ne porte rien : ni chemin ni choix ne
/// viennent de l'interface.
#[cfg(feature = "droits")]
pub(super) fn installer_eleve(_demande: &Value) -> Result<Value, String> {
    let dossier = super::reserver(Dossier::du_profil().map_err(|e| e.to_string())?)?;
    let exe = std::env::current_exe().map_err(|e| format!("L'exe de l'appli est introuvable : {e}"))?;
    let (installe, de_cote) = ranger(&dossier, &exe)?;
    Ok(serde_json::json!({
        "installe": installe.to_string_lossy(),
        "de_cote": de_cote.map(|c| c.to_string_lossy().into_owned()),
    }))
}

/// Lance l'exe installé et arrête celui-ci. La place d'exemplaire unique est rendue d'abord : sinon le nouveau
/// lancement la trouverait prise et s'arrêterait aussitôt.
pub fn relancer(app: &AppHandle, exe: &Path) -> Result<(), String> {
    tauri_plugin_single_instance::destroy(app);
    let mut commande = Command::new(exe);
    if let Some(dossier) = exe.parent() {
        commande.current_dir(dossier);
    }
    commande.spawn().map_err(|e| {
        format!(
            "L'appli est installée mais n'a pas pu être relancée : {e}. Lance-la depuis {}.",
            exe.display()
        )
    })?;
    app.exit(0);
    Ok(())
}

/// L'installation est refusée : l'appli se ferme (décision 0008), sans rien avoir écrit hors de son dossier de
/// données.
#[tauri::command(rename = "socle_refuser_installation")]
pub fn refuser_installation(app: AppHandle) {
    app.exit(0);
}

/// Ce que l'installation demande à Windows.
#[cfg(windows)]
mod systeme {
    use windows::Win32::UI::Shell::IsUserAnAdmin;

    /// L'appli tourne-t-elle avec les droits administrateur ?
    #[allow(unsafe_code)]
    pub fn est_eleve() -> bool {
        // SAFETY : fonction sans paramètre, qui ne fait que lire le jeton du processus.
        unsafe { IsUserAnAdmin() }.as_bool()
    }
}

/// Hors de Windows (tests, outils) : pas de droits administrateur.
#[cfg(not(windows))]
mod systeme {
    pub fn est_eleve() -> bool {
        false
    }
}
