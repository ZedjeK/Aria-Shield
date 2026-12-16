//! Les commandes générales du socle que l'interface peut appeler. Chacune figure aussi dans `liste.rs` et dans la
//! capacité de sa fenêtre, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.

use crate::journal::Operation;
use crate::sauvegardes::{self, Sauvegarde};
use crate::{Reglages, ancienne_version, diagnostic, donnees, identite, installation, journal, reprise};
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};

use super::Etat;

/// Ce que l'interface affiche de l'appli.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Identite {
    nom: &'static str,
    version: &'static str,
    promesse: &'static str,
    en_fond: bool,
    dossier: String,
    /// Où l'appli s'installe : `programme\` dans le dossier de données, ou son dossier réservé.
    programme: String,
    /// Les modules en option activés (`fichiers`…) : l'interface montre leurs réglages.
    modules: Vec<&'static str>,
    /// Les dossiers que « Supprimer aussi mes données » garde, avec ce qu'ils contiennent : le dialogue les nomme.
    garder: Vec<Garde>,
}

/// Les réglages propres de l'appli sont-ils privés (`Appli::diagnostic_sans_reglages_propres`) ?
pub struct ReglagesPrives(pub bool);

/// Un dossier gardé à l'effacement des données.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Garde {
    nom: String,
    pourquoi: String,
}

/// Ce que « Supprimer aussi mes données » laisserait en place, au moment où le dialogue s'ouvre ; ou la raison pour
/// laquelle l'appli refuse d'effacer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AGarder {
    garder: Vec<Garde>,
    refus: Option<String>,
}

#[tauri::command(async, rename = "socle_gardes")]
pub fn gardes(etat: State<'_, Etat>) -> AGarder {
    match crate::desinstallation::a_garder(&etat.dossier, etat.garder_a_l_effacement) {
        Ok(gardes) => AGarder {
            garder: gardes
                .into_iter()
                .map(|(nom, pourquoi)| Garde { nom, pourquoi })
                .collect(),
            refus: None,
        },
        Err(raison) => AGarder {
            garder: Vec::new(),
            refus: Some(raison),
        },
    }
}

#[tauri::command(rename = "socle_identite")]
pub fn identite(etat: State<'_, Etat>) -> Identite {
    Identite {
        nom: identite::nom(),
        version: identite::version(),
        promesse: identite::promesse(),
        en_fond: identite::en_fond(),
        dossier: etat.dossier.racine().display().to_string(),
        programme: etat.dossier.programme().display().to_string(),
        modules: modules(),
        garder: etat
            .garder_a_l_effacement
            .iter()
            .map(|&(nom, pourquoi)| Garde {
                nom: nom.to_owned(),
                pourquoi: pourquoi.to_owned(),
            })
            .collect(),
    }
}

#[tauri::command(rename = "socle_lire_reglages")]
pub fn lire_reglages(etat: State<'_, Etat>) -> Reglages {
    Reglages::charger(&etat.dossier)
}

/// Enregistre les réglages et renvoie ceux qui ont vraiment été écrits (bornes ramenées).
#[tauri::command(rename = "socle_enregistrer_reglages")]
pub fn enregistrer_reglages(
    #[allow(unused_variables)] app: tauri::AppHandle,
    etat: State<'_, Etat>,
    reglages: Reglages,
    avant: Option<Reglages>,
) -> Result<Reglages, String> {
    let mut reglages = reglages.assaini();
    // La fenêtre dit ce qu'elle avait lu : seuls ses changements s'écrivent, le reste du fichier est gardé.
    if let Some(avant) = avant {
        reglages = Reglages::fusionner(&avant.assaini(), &reglages, &Reglages::charger(&etat.dossier))
            .map_err(|e| format!("réglages non enregistrés : {e}"))?
            .assaini();
    }
    reglages
        .enregistrer(&etat.dossier)
        .map_err(|e| format!("réglages non enregistrés : {e}"))?;
    // Moins de fichiers récents gardés : la liste se coupe tout de suite. Un échec la laisse plus longue, sans gêne.
    #[cfg(feature = "fichiers")]
    let _ = crate::recents::couper(&etat.dossier, reglages.fichiers_recents);
    // Les raccourcis suivent les réglages, même changés autrement que par leur panneau.
    #[cfg(feature = "raccourcis")]
    super::raccourcis::appliquer(&app);
    // Le journal dit déjà quels réglages ont changé (Reglages::enregistrer).
    Ok(reglages)
}

/// Les dernières opérations du journal, la plus récente d'abord.
#[tauri::command(rename = "socle_lire_journal")]
pub fn lire_journal(etat: State<'_, Etat>) -> Vec<Operation> {
    let mut operations = journal::lire(&etat.dossier);
    operations.reverse();
    operations
}

/// Quitte l'appli, icône de notification comprise.
#[tauri::command(rename = "socle_quitter")]
pub fn quitter(app: AppHandle) {
    app.exit(0);
}

/// Le diagnostic à coller dans un signalement de bug : rien n'est envoyé, l'interface le copie dans le
/// presse-papiers. Aucun secret, et le chemin du profil devient `%USERPROFILE%` (voir `crate::diagnostic`).
#[tauri::command(rename = "socle_diagnostic")]
pub fn diagnostic(etat: State<'_, Etat>, prives: State<'_, ReglagesPrives>) -> String {
    let build = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join(installation::INFOS_BUILD)))
        .and_then(|chemin| std::fs::read_to_string(chemin).ok());
    let contexte = diagnostic::Contexte {
        build,
        windows: diagnostic::version_windows(),
        webview2: tauri::webview_version().ok(),
        profil: std::env::var("USERPROFILE").ok(),
    };
    if prives.0 {
        diagnostic::texte_sans_reglages_propres(&etat.dossier, &contexte)
    } else {
        diagnostic::texte(&etat.dossier, &contexte)
    }
}

/// Les sauvegardes du dossier de données, la plus récente d'abord.
#[tauri::command(rename = "socle_lister_sauvegardes")]
pub fn lister_sauvegardes(etat: State<'_, Etat>) -> Vec<Sauvegarde> {
    sauvegardes::lister(&etat.dossier)
}

/// Restaure une sauvegarde après avoir sauvegardé l'état actuel ; l'interface relit ce qui a pu changer
/// (événement « restauree »).
#[tauri::command(async, rename = "socle_restaurer_sauvegarde")]
pub fn restaurer_sauvegarde(app: AppHandle, etat: State<'_, Etat>, nom: String) -> Result<String, String> {
    let fichier = sauvegardes::restaurer(&etat.dossier, &nom)?;
    let fichier = donnees::chemin_lisible(&fichier);
    let _ = app.emit("restauree", &fichier);
    Ok(fichier)
}

/// Ce que la restauration d'une sauvegarde changerait, champ par champ, pour un fichier JSON.
#[tauri::command(rename = "socle_comparer_sauvegarde")]
pub fn comparer_sauvegarde(etat: State<'_, Etat>, nom: String) -> Result<sauvegardes::Comparaison, String> {
    sauvegardes::comparer(&etat.dossier, &nom)
}

/// L'interface de la fenêtre principale s'est montée : la surveillance de la fenêtre vide s'arrête, et le journal le
/// note une fois par lancement (« interface montée »). Une autre fenêtre (menu, installation) ne compte pas.
#[tauri::command(rename = "socle_interface_montee")]
pub fn interface_montee(webview: tauri::Webview, etat: State<'_, Etat>) {
    if webview.label() != super::FENETRE {
        return;
    }
    if !etat.interface_montee.swap(true, Ordering::SeqCst) {
        journal::consigner(&etat.dossier, "lancement", "interface montée");
    }
}

/// Au plus tant d'erreurs de l'interface notées par lancement : une erreur répétée à chaque image ne remplit pas le
/// journal.
const ERREURS_INTERFACE_MAX: u32 = 5;

/// Une erreur JavaScript de l'interface, notée au journal en une ligne courte (genre « interface ») ; au-delà de
/// [`ERREURS_INTERFACE_MAX`] par lancement, les suivantes sont ignorées.
#[tauri::command(rename = "socle_erreur_interface")]
pub fn erreur_interface(etat: State<'_, Etat>, message: String) {
    if etat.erreurs_interface.fetch_add(1, Ordering::SeqCst) < ERREURS_INTERFACE_MAX {
        journal::consigner(&etat.dossier, "interface", &ligne_erreur_interface(&message));
    }
}

/// Le message d'une erreur de l'interface, sur une ligne, borné comme celui d'un plantage.
pub(crate) fn ligne_erreur_interface(message: &str) -> String {
    let ligne = message.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut courte: String = ligne.chars().take(crate::plantage::MESSAGE_MAX).collect();
    if courte.len() < ligne.len() {
        courte.push('…');
    }
    format!("erreur : {courte}")
}

/// La fenêtre principale est-elle affichée (ni cachée, ni réduite) ? L'état de départ du fond animé, qui suit
/// ensuite l'événement `visibilite` : une appli lancée à l'ouverture de session démarre fenêtre cachée.
#[tauri::command(rename = "socle_fenetre_affichee")]
pub fn fenetre_affichee(app: AppHandle) -> bool {
    app.get_webview_window(super::FENETRE)
        .is_none_or(|fenetre| super::affichee(&fenetre))
}

/// Le bilan de la reprise des données d'une ancienne version, si elle a eu lieu.
#[tauri::command(rename = "socle_bilan_reprise")]
pub fn bilan_reprise(etat: State<'_, Etat>) -> Option<reprise::Bilan> {
    reprise::bilan(&etat.dossier)
}

/// Ce qui reste de l'ancienne version, si l'appli en déclare (`Appli::ancienne_version`) ; rien sinon. Hors du fil
/// de l'interface : les tailles et la liste des processus se lisent sur le disque et dans Windows.
#[tauri::command(async, rename = "socle_apercu_ancienne_version")]
pub fn apercu_ancienne_version(etat: State<'_, Etat>) -> Option<ancienne_version::Apercu> {
    etat.ancienne.as_ref().map(|restes| ancienne_version::Apercu {
        avertissement: etat.avertissement_ancienne.clone(),
        ..ancienne_version::apercu(&etat.dossier, restes)
    })
}

/// Note que la fenêtre a proposé d'elle-même de ranger l'ancienne version : elle ne le refera plus, le rangement
/// reste dans les Paramètres.
#[tauri::command(rename = "socle_ancienne_version_proposee")]
pub fn ancienne_version_proposee(etat: State<'_, Etat>) -> Result<(), String> {
    ancienne_version::noter_proposee(&etat.dossier)
        .map_err(|e| format!("le témoin de la proposition n'a pas pu être écrit : {e}"))
}

/// Range ce qui reste de l'ancienne version dans `sauvegardes\ancienne-version-<date>\`, à la demande de
/// l'utilisateur ; rien n'est supprimé.
#[tauri::command(async, rename = "socle_ranger_ancienne_version")]
pub fn ranger_ancienne_version(etat: State<'_, Etat>) -> Result<ancienne_version::Rangement, String> {
    let restes = etat
        .ancienne
        .as_ref()
        .ok_or_else(|| "cette appli ne déclare pas d'ancienne version".to_owned())?;
    ancienne_version::ranger(&etat.dossier, restes).map_err(|e| format!("rien n'a été rangé : {e}"))
}

/// Les modules en option activés, par leur nom.
fn modules() -> Vec<&'static str> {
    vec![
        #[cfg(feature = "fichiers")]
        "fichiers",
        #[cfg(feature = "liens")]
        "liens",
        #[cfg(feature = "notifications")]
        "notifications",
        #[cfg(feature = "raccourcis")]
        "raccourcis",
        #[cfg(feature = "droits")]
        "droits",
        #[cfg(feature = "echanges")]
        "echanges",
    ]
}

#[cfg(test)]
mod tests {
    use super::ligne_erreur_interface;

    #[test]
    fn une_erreur_de_l_interface_tient_sur_une_ligne_courte() {
        assert_eq!(
            ligne_erreur_interface("TypeError: o.toString\n  is read-only (index.js:3)"),
            "erreur : TypeError: o.toString is read-only (index.js:3)"
        );
        let longue = ligne_erreur_interface(&"é".repeat(400));
        assert_eq!(longue.chars().count(), "erreur : ".chars().count() + 300 + 1);
        assert!(longue.ends_with('…'));
    }
}
