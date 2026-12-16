//! Réglages de WebView2 que le socle pose sur chaque fenêtre de l'appli, celles du socle comme celles de l'appli.
//!
//! SmartScreen est coupé par l'API que Microsoft documente (`ICoreWebView2Settings8::IsReputationCheckingRequired`) :
//! une appli Aria n'affiche que son propre contenu et ouvre les liens dans le navigateur de l'utilisateur, la
//! vérification des sites par Microsoft n'y protège rien et contacte ses serveurs. Microsoft déconseille les
//! arguments du navigateur en production : le socle n'en ajoute aucun.
//!
//! Ce module ne coupe pas ce que l'appli ne peut pas régler : les données de diagnostic que Windows autorise, le
//! service de configuration d'Edge, les rapports de plantage (docs/CONTRAT.md, « Limites à connaître »).

use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Webview, Wry};

use crate::journal;

use super::Etat;

/// Le greffon qui pose les réglages sur chaque fenêtre, dès qu'elle est créée.
pub(super) fn greffon() -> TauriPlugin<Wry> {
    Builder::new("aria-webview2")
        .on_webview_ready(|webview| regler(&webview))
        .build()
}

/// Coupe SmartScreen dans la fenêtre ; un échec est noté au journal, la fenêtre s'ouvre quand même.
fn regler(webview: &Webview<Wry>) {
    let dossier = webview.try_state::<Etat>().map(|etat| etat.dossier.clone());
    let etiquette = webview.label().to_owned();
    let resultat = webview.with_webview(move |plateforme| {
        if let Err(e) = sans_smartscreen(&plateforme.controller())
            && let Some(dossier) = &dossier
        {
            journal::consigner(
                dossier,
                "webview2",
                &format!("{etiquette} : SmartScreen non coupé ({e})"),
            );
        }
    });
    if let Err(e) = resultat
        && let Some(etat) = webview.try_state::<Etat>()
    {
        journal::consigner(&etat.dossier, "webview2", &format!("réglages non posés : {e}"));
    }
}

/// Demande à WebView2 de ne plus vérifier la réputation des pages et des téléchargements (SmartScreen).
fn sans_smartscreen(
    controleur: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
) -> windows::core::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings8;
    use windows::core::Interface;

    // SAFETY : le contrôleur vient de Tauri et reste valide pendant l'appel, fait sur le fil de la fenêtre.
    #[allow(unsafe_code)]
    let coeur = unsafe { controleur.CoreWebView2()? };
    // SAFETY : `coeur` est une interface COM valide, obtenue juste au-dessus.
    #[allow(unsafe_code)]
    let reglages = unsafe { coeur.Settings()? };
    // Absente d'un WebView2 antérieur à 1.0.1722.45 : l'erreur remonte et se note au journal.
    let reglages = reglages.cast::<ICoreWebView2Settings8>()?;
    // SAFETY : `reglages` est une interface COM valide ; la valeur est un simple booléen.
    #[allow(unsafe_code)]
    unsafe {
        reglages.SetIsReputationCheckingRequired(false)
    }
}
