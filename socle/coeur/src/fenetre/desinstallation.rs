//! « Désinstaller », dans les Paramètres (vue `Parametres.svelte`) : retire le démarrage automatique, le raccourci
//! du Bureau s'il pointe vers l'appli, puis `programme\` : tout de suite si l'exe en cours n'en vient pas, sinon par
//! une copie de l'exe, une fois l'appli fermée (par « Fermer l'appli », ou de toute autre façon : voir
//! [`a_la_sortie`]). Les données restent, sauf si l'utilisateur coche « Supprimer aussi mes données » : la copie de
//! l'exe efface alors tout le dossier de données une fois l'appli fermée. Le dossier commun `.Aria` n'est jamais
//! touché.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::desinstallation::{self, Programme};
use crate::installation::nom_exe;
use crate::{Dossier, journal};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use super::Etat;
use super::icone::MENU;
use super::raccourci;

/// Le genre des lignes du journal.
const GENRE: &str = "désinstallation";

/// Ce que la copie de fin attend au plus la fermeture de l'appli.
const ATTENTE_FERMETURE: Duration = Duration::from_secs(60);

/// Ce que la copie de fin reprend au plus la suppression d'un fichier encore verrouillé.
const REPRISE: Duration = Duration::from_secs(5);

const PORTABLE: &str = "aucune appli installée (mode portable)";
const A_LA_FERMETURE: &str = "sera supprimé une fois l'appli fermée";
const CONFIE: &str = "Programme : confié à une copie de l'exe, supprimé une fois l'appli fermée";
const HORS_DU_CACHE: &str = "Programme : rien supprimé, la copie de fin ne tourne pas depuis le cache";
const PAS_FERMEE: &str = "Programme : rien supprimé, l'appli ne s'est pas fermée à temps";
const EFFACEES_A_LA_FERMETURE: &str = "seront effacées une fois l'appli fermée";

/// Une étape de la désinstallation, telle que l'interface la montre.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Etape {
    etape: &'static str,
    reussie: bool,
    bilan: String,
}

/// Ce que la désinstallation a fait.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanDesinstallation {
    etapes: Vec<Etape>,
    /// Le dossier de données, gardé.
    donnees: String,
    /// `programme\` ou les données seront supprimés une fois l'appli fermée : l'interface propose de la fermer.
    a_la_fermeture: bool,
    /// Le dossier de données sera effacé une fois l'appli fermée.
    donnees_effacees: bool,
}

/// Les étapes faites, notées au journal au fur et à mesure.
struct Suivi<'a> {
    dossier: &'a Dossier,
    etapes: Vec<Etape>,
}

impl Suivi<'_> {
    fn noter(&mut self, etape: &'static str, issue: Result<String, String>) {
        let (reussie, bilan) = match issue {
            Ok(bilan) => (true, bilan),
            Err(bilan) => (false, bilan),
        };
        journal::consigner(self.dossier, GENRE, &format!("{etape} : {bilan}"));
        self.etapes.push(Etape {
            etape,
            reussie,
            bilan,
        });
    }
}

/// Désinstalle : démarrage automatique, raccourci du Bureau, puis `programme\` (tout de suite, ou une fois l'appli
/// fermée). Chaque étape est tentée même si une autre échoue ; le bilan dit laquelle. Les données restent, sauf avec
/// `effacer_donnees` (case cochée par l'utilisateur) : elles sont alors effacées une fois l'appli fermée.
// Sur un fil à part : la copie ne fige pas la fenêtre.
#[tauri::command(async, rename = "socle_desinstaller")]
pub fn desinstaller(
    app: AppHandle,
    etat: State<'_, Etat>,
    effacer_donnees: bool,
) -> Result<BilanDesinstallation, String> {
    let exe = std::env::current_exe().map_err(|e| format!("L'exe de l'appli est introuvable : {e}"))?;
    let programme = etat.dossier.programme();
    let mut suivi = Suivi {
        dossier: &etat.dossier,
        etapes: Vec::new(),
    };

    let demarrage = oublier_demarrage(&etat.dossier)
        .map(|retire| if retire { "retiré" } else { "aucune entrée" }.to_owned())
        .map_err(|e| format!("pas retiré : {e}"));
    suivi.noter("Démarrage avec Windows", demarrage);
    // Le menu de l'icône relit sa case « Démarrer avec Windows » ; sans icône, personne n'écoute.
    let _ = app.emit_to(MENU, "etat-icone", ());

    let installe = programme.join(nom_exe());
    let raccourci = retirer_raccourci(&app, &[installe.as_path(), exe.as_path()]);
    suivi.noter("Raccourci du Bureau", raccourci);

    #[cfg(feature = "fichiers")]
    suivi.noter(
        "Associations de fichiers",
        super::fichiers::retirer_associations(),
    );
    #[cfg(feature = "notifications")]
    suivi.noter("Notifications", super::notifications::retirer_inscription());

    let sort = sort_du_programme(&etat.dossier, &exe);
    let issue = match sort {
        Programme::Absent => Ok(PORTABLE.to_owned()),
        Programme::Maintenant => desinstallation::vider_programme(&programme).resume(&programme),
        Programme::ALaFermeture => Ok(A_LA_FERMETURE.to_owned()),
    };
    suivi.noter("Programme", issue);
    // Quelle que soit la façon dont l'appli se fermera, programme\ sera confié à la copie de fin.
    if sort == Programme::ALaFermeture {
        etat.desinstallee.store(true, Ordering::SeqCst);
    }

    let donnees = choisir_les_donnees(
        &etat.effacer_donnees,
        &etat.dossier,
        effacer_donnees,
        etat.garder_a_l_effacement,
    );
    let donnees_effacees = matches!(donnees, Some(Ok(_)));
    if let Some(issue) = donnees {
        suivi.noter("Données", issue);
    }

    Ok(BilanDesinstallation {
        etapes: suivi.etapes,
        donnees: etat.dossier.racine().display().to_string(),
        a_la_fermeture: sort == Programme::ALaFermeture || donnees_effacees,
        donnees_effacees,
    })
}

/// L'étape « Données » : `a_la_fermeture` dit si elles seront effacées une fois l'appli fermée. Le dernier choix seul
/// compte : une désinstallation sans la case annule un effacement demandé plus tôt. Rend le bilan de l'étape ; rien
/// sans la case.
fn choisir_les_donnees(
    a_la_fermeture: &AtomicBool,
    dossier: &Dossier,
    effacer: bool,
    gardes: &[(&str, &str)],
) -> Option<Result<String, String>> {
    a_la_fermeture.store(false, Ordering::SeqCst);
    if !effacer {
        return None;
    }
    let racine = dossier.racine();
    Some(if !effacable(racine) {
        Err(format!(
            "gardées : {} n'est pas un dossier de données d'appli Aria",
            racine.display()
        ))
    } else if let Err(raison) = desinstallation::a_garder(dossier, gardes) {
        Err(format!("gardées : {raison}"))
    } else {
        a_la_fermeture.store(true, Ordering::SeqCst);
        Ok(EFFACEES_A_LA_FERMETURE.to_owned())
    })
}

/// Le dossier de l'utilisateur, parent du dossier de données.
fn profil() -> Option<std::path::PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .filter(|p| !p.is_empty())
        .map(std::path::PathBuf::from)
}

/// Le dossier de données est-il bien `<profil>\.Aria-<Nom>` de cette appli ? Sinon, rien ne s'efface.
fn effacable(racine: &Path) -> bool {
    racine.file_name().and_then(|n| n.to_str()) == Some(crate::identite::dossier_donnees())
        && profil().is_some_and(|p| desinstallation::racine_effacable(racine, &p))
}

/// Retire le raccourci du Bureau s'il pointe vers l'appli ; un raccourci vers autre chose reste.
fn retirer_raccourci(app: &AppHandle, exes: &[&Path]) -> Result<String, String> {
    let Some(lien) = raccourci::chemin(app) else {
        return Ok("Bureau introuvable, rien à retirer".to_owned());
    };
    if !lien.is_file() {
        return Ok("aucun raccourci".to_owned());
    }
    let cible = raccourci::cible(&lien).map_err(|e| format!("cible illisible, gardé : {e}"))?;
    if !desinstallation::raccourci_a_nous(&cible, exes) {
        return Ok("il pointe vers un autre programme : gardé".to_owned());
    }
    fs::remove_file(&lien).map_err(|e| format!("pas retiré : {e}"))?;
    Ok("retiré".to_owned())
}

/// Ferme l'appli après la désinstallation. Si elle tourne depuis `programme\`, une copie de l'exe, rangée dans le
/// cache, attend sa fermeture puis vide `programme\`.
#[tauri::command(rename = "socle_fermer_apres_desinstallation")]
pub fn fermer_apres_desinstallation(app: AppHandle, etat: State<'_, Etat>) -> Result<(), String> {
    confier(
        &etat.dossier,
        etat.effacer_donnees.load(Ordering::SeqCst),
        etat.garder_a_l_effacement,
    )?;
    // Confié : la fermeture n'a plus à le faire.
    etat.desinstallee.store(false, Ordering::SeqCst);
    etat.effacer_donnees.store(false, Ordering::SeqCst);
    app.exit(0);
    Ok(())
}

/// À la fermeture de l'appli : désinstallée sans passer par « Fermer l'appli » (Quitter, croix), `programme\` est
/// confié maintenant à la copie de fin. Un échec est noté au journal : il n'y a plus de fenêtre pour le dire.
pub fn a_la_sortie(etat: &Etat) {
    let desinstallee = etat.desinstallee.swap(false, Ordering::SeqCst);
    let effacer = etat.effacer_donnees.swap(false, Ordering::SeqCst);
    if !desinstallee && !effacer {
        return;
    }
    if let Err(e) = confier(&etat.dossier, effacer, etat.garder_a_l_effacement) {
        journal::consigner(&etat.dossier, GENRE, &format!("Programme : {e}"));
    }
}

/// Retire le démarrage avec Windows : l'entrée du registre et, pour une appli élevée, sa tâche planifiée. Vrai s'il y
/// avait quelque chose à retirer.
fn oublier_demarrage(dossier: &Dossier) -> std::io::Result<bool> {
    let entree = systeme::oublier_demarrage()?;
    // La tâche élevée ne se retire qu'avec les droits : sans eux, la copie élevée s'en charge à la fermeture.
    #[cfg(all(windows, feature = "droits"))]
    if dossier.reserve().is_some() && super::installation::est_eleve() {
        let tache = crate::demarrage::tache::windows::oublier(crate::demarrage::nom_valeur())?;
        return Ok(tache | entree);
    }
    let _ = dossier;
    Ok(entree)
}

/// Ce qu'il advient du programme. Celui d'une appli élevée part toujours à la fermeture, dossier entier : il porte
/// aussi le dossier de WebView2, ouvert même quand l'appli tourne depuis le zip.
fn sort_du_programme(dossier: &Dossier, exe: &Path) -> Programme {
    match desinstallation::sort_de_programme(exe, &dossier.programme()) {
        Programme::Maintenant if dossier.reserve().is_some() => Programme::ALaFermeture,
        sort => sort,
    }
}

/// Pour une appli élevée : aucune copie de l'exe dans le profil, d'où un programme sans droits pourrait la remplacer
/// avant son lancement. `cmd`, de Windows, retire le dossier réservé une fois l'appli fermée.
fn confier_sans_copie(dossier: &Dossier, effacer: bool, gardes: &[(&str, &str)]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("L'exe de l'appli est introuvable : {e}"))?;
    let programme = dossier.programme();
    if sort_du_programme(dossier, &exe) == Programme::ALaFermeture {
        let a_la_main = format!(
            "Supprime {} à la main, une fois l'appli fermée.",
            programme.display()
        );
        let commande = systeme::commande_effacement(&programme).ok_or_else(|| a_la_main.clone())?;
        systeme::effacer_apres(&commande)
            .map_err(|e| format!("Préparation impossible : {e}. {a_la_main}"))?;
        journal::consigner(dossier, GENRE, "Programme : retiré à la fermeture");
    }
    if effacer {
        effacer_donnees(dossier, gardes);
    }
    Ok(())
}

/// Dans la copie élevée : retire la tâche de démarrage et le dossier du programme d'une appli élevée, une fois
/// l'appli fermée. Les données ne sont pas touchées.
#[cfg(feature = "droits")]
pub(super) fn retirer_eleve(_demande: &serde_json::Value) -> Result<serde_json::Value, String> {
    let dossier = super::reserver(Dossier::du_profil().map_err(|e| e.to_string())?)?;
    #[cfg(windows)]
    crate::demarrage::tache::windows::oublier(crate::demarrage::nom_valeur())
        .map_err(|e| format!("la tâche de démarrage n'a pas pu être retirée : {e}"))?;
    confier_sans_copie(&dossier, false, &[])?;
    Ok(serde_json::Value::Null)
}

/// Lance la copie de l'exe qui videra `programme\` (si l'appli tourne depuis là) et, avec `effacer`, tout le dossier
/// de données, une fois l'appli fermée. Une appli élevée s'en passe, quelle que soit la façon dont elle se ferme
/// ([`confier_sans_copie`]).
fn confier(dossier: &Dossier, effacer: bool, gardes: &[(&str, &str)]) -> Result<(), String> {
    if dossier.reserve().is_some() {
        #[cfg(feature = "droits")]
        if !super::installation::est_eleve() {
            // Le programme part par une copie élevée ; les données, elles, s'effacent ensuite sans les droits.
            super::droits::lancer_la_copie(dossier, super::droits::RETIRER, &serde_json::Value::Null)?;
            if !effacer {
                return Ok(());
            }
        } else {
            return confier_sans_copie(dossier, effacer, gardes);
        }
        #[cfg(not(feature = "droits"))]
        return confier_sans_copie(dossier, effacer, gardes);
    }
    let exe = std::env::current_exe().map_err(|e| format!("L'exe de l'appli est introuvable : {e}"))?;
    let programme = dossier.programme();
    if desinstallation::sort_de_programme(&exe, &programme) != Programme::ALaFermeture && !effacer {
        return Ok(());
    }
    let a_effacer = if effacer {
        dossier.racine()
    } else {
        programme.as_path()
    };
    let a_la_main = format!(
        "Supprime {} à la main, une fois l'appli fermée.",
        a_effacer.display()
    );
    let echec = |e: std::io::Error| format!("Préparation impossible : {e}. {a_la_main}");
    let aide = desinstallation::preparer_aide(&exe, &dossier.cache()).map_err(echec)?;
    // La copie tourne seule : l'appli ne l'attend pas, elle se ferme juste après.
    let mut copie = Command::new(&aide);
    copie
        .arg(desinstallation::ARGUMENT_FINIR)
        .arg(std::process::id().to_string())
        .current_dir(dossier.racine());
    if effacer {
        copie.arg(desinstallation::ARGUMENT_EFFACER);
    }
    let _copie = copie.spawn().map_err(echec)?;
    journal::consigner(dossier, GENRE, CONFIE);
    Ok(())
}

/// La copie de l'exe, lancée avec `--finir-desinstallation <numéro>` : attend la fin de l'appli, vide
/// `programme\` et note le bilan au journal. Avec `effacer`, efface ensuite tout le dossier de données, elle comprise
/// (par `cmd`, une fois arrêtée). Seulement depuis `cache\desinstallation\` ; ailleurs, rien.
pub fn finir(dossier: &Dossier, processus: u32, effacer: bool, gardes: &[(&str, &str)]) {
    let cache = dossier.cache();
    let aide = std::env::current_exe().is_ok_and(|exe| desinstallation::est_l_aide(&exe, &cache));
    if !aide {
        journal::consigner(dossier, GENRE, HORS_DU_CACHE);
        return;
    }
    if !systeme::attendre_fin(processus, ATTENTE_FERMETURE) {
        journal::consigner(dossier, GENRE, PAS_FERMEE);
        return;
    }
    // Le programme d'une appli élevée ne se vide qu'avec les droits : sans eux, une copie élevée s'en charge.
    if dossier.reserve().is_none() || droits_admin() {
        let programme = dossier.programme();
        let bilan = desinstallation::vider_programme_en_attendant(&programme, REPRISE);
        let texte = match bilan.resume(&programme) {
            Ok(texte) | Err(texte) => texte,
        };
        journal::consigner(dossier, GENRE, &format!("Programme : {texte}"));
    }
    if effacer {
        effacer_donnees(dossier, gardes);
    }
}

/// L'appli tourne-t-elle avec les droits administrateur ?
fn droits_admin() -> bool {
    #[cfg(feature = "droits")]
    return super::installation::est_eleve();
    #[cfg(not(feature = "droits"))]
    false
}

/// Efface le dossier de données : tout de suite, sauf la copie de fin, qui tourne, et les dossiers que l'appli garde
/// (`Appli::garder_a_l_effacement` et `Appli::garder_selon`, relus à cet instant) ; puis, par `cmd`, une fois la copie arrêtée, le dossier entier, ou seulement
/// `cache\` s'il y a des dossiers gardés. Rien n'est effacé si le dossier n'est pas celui d'une appli Aria.
fn effacer_donnees(dossier: &Dossier, gardes: &[(&str, &str)]) {
    let racine = dossier.racine();
    let Some(_profil) = profil().filter(|_| effacable(racine)) else {
        journal::consigner(
            dossier,
            GENRE,
            "Données : gardées, le dossier n'est pas celui d'une appli Aria",
        );
        return;
    };
    let gardes = match desinstallation::a_garder(dossier, gardes) {
        Ok(gardes) => gardes,
        Err(raison) => {
            journal::consigner(dossier, GENRE, &format!("Données : gardées, {raison}"));
            return;
        }
    };
    let noms: Vec<&str> = gardes.iter().map(|(nom, _)| nom.as_str()).collect();
    let gardes_presents: Vec<&str> = noms
        .iter()
        .copied()
        .filter(|nom| racine.join(nom).exists())
        .collect();
    let restes = desinstallation::effacer_donnees_sauf_aide(racine, &noms);
    // Avec des dossiers gardés, le dossier de données reste : cmd n'emporte que cache\, où tourne la copie de fin.
    let cible = if gardes_presents.is_empty() {
        racine.to_path_buf()
    } else {
        dossier.cache()
    };
    let Some(commande) = systeme::commande_effacement(&cible) else {
        // Le journal a déjà été effacé : il est recréé pour dire ce qui reste.
        journal::consigner(
            dossier,
            GENRE,
            "Données : effacées, sauf la copie de fin (chemin que cmd ne peut pas lire) : supprime le dossier à la main",
        );
        return;
    };
    // Cette ligne part avec le dossier si cmd l'efface ; elle ne reste que si l'effacement a échoué.
    let mut note = if gardes_presents.is_empty() {
        format!(
            "Données : pas entièrement effacées, supprime {} à la main",
            racine.display()
        )
    } else {
        format!(
            "Données : effacées, sauf {} (gardés par l'appli), dans {}",
            gardes_presents.join(", "),
            racine.display()
        )
    };
    if !restes.is_empty() {
        note.push_str(&format!(
            " (encore utilisés au premier essai : {})",
            restes.join(" ; ")
        ));
    }
    if let Err(e) = systeme::effacer_apres(&commande) {
        note.push_str(&format!(" (cmd n'a pas pu être lancé : {e})"));
    }
    journal::consigner(dossier, GENRE, &note);
}

/// Ce que la désinstallation demande à Windows.
#[cfg(windows)]
mod systeme {
    use std::io;
    use std::time::Duration;

    use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};

    use crate::demarrage::windows::systeme32;

    /// Retire le démarrage automatique : `Run` et `StartupApproved`. Vrai s'il y avait une entrée à retirer.
    pub fn oublier_demarrage() -> io::Result<bool> {
        crate::demarrage::windows::oublier_et_dire()
    }

    /// La ligne que `cmd` exécutera pour effacer `chemin` ; rien si elle ne peut pas l'écrire sans risque.
    pub fn commande_effacement(chemin: &std::path::Path) -> Option<String> {
        crate::desinstallation::commande_effacement(chemin, &systeme32().join("ping.exe"))
    }

    /// Lance `cmd` avec cette ligne, sans fenêtre, depuis `System32`, sans l'attendre : ni lui ni `ping` ne se
    /// cherchent dans un dossier de l'utilisateur.
    pub fn effacer_apres(ligne: &str) -> io::Result<()> {
        use std::os::windows::process::CommandExt;
        /// Pas de console pour cmd.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let systeme = systeme32();
        std::process::Command::new(systeme.join("cmd.exe"))
            .raw_arg(ligne)
            .current_dir(&systeme)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
    }

    /// Attend la fin du processus, au plus `delai`. Vrai s'il s'est terminé, ou si son numéro n'existe plus (déjà
    /// terminé) ; faux s'il tourne encore ou ne s'ouvre pas pour une autre raison (accès refusé).
    #[allow(unsafe_code)]
    pub fn attendre_fin(processus: u32, delai: Duration) -> bool {
        let millisecondes = u32::try_from(delai.as_millis()).unwrap_or(u32::MAX);
        // SAFETY : le handle ouvert ici ne sert que dans ce bloc, puis il est fermé ; aucun tampon n'est passé.
        unsafe {
            let handle = match OpenProcess(PROCESS_SYNCHRONIZE, false, processus) {
                Ok(handle) => handle,
                Err(e) => return e.code() == ERROR_INVALID_PARAMETER.to_hresult(),
            };
            let attente = WaitForSingleObject(handle, millisecondes);
            // Un handle qui ne se ferme pas sera rendu à la fin du processus, juste après.
            let _ = CloseHandle(handle);
            attente == WAIT_OBJECT_0
        }
    }
}

/// Hors de Windows (tests, outils) : ni registre ni attente.
#[cfg(not(windows))]
mod systeme {
    use std::io;
    use std::time::Duration;

    pub fn oublier_demarrage() -> io::Result<bool> {
        Ok(false)
    }

    pub fn attendre_fin(_processus: u32, _delai: Duration) -> bool {
        true
    }

    pub fn commande_effacement(chemin: &std::path::Path) -> Option<String> {
        crate::desinstallation::commande_effacement(chemin, std::path::Path::new("ping"))
    }

    pub fn effacer_apres(_ligne: &str) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "Windows seulement"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La case cochée, « Plus tard », puis une désinstallation sans la case : les données doivent rester.
    #[test]
    fn une_desinstallation_sans_la_case_annule_l_effacement_demande_avant() {
        let temp = tempfile::tempdir().unwrap();
        let a_la_fermeture = AtomicBool::new(true);
        let issue = choisir_les_donnees(&a_la_fermeture, &Dossier::a(temp.path()), false, &[]);
        assert!(issue.is_none());
        assert!(!a_la_fermeture.load(Ordering::SeqCst));
    }
}
