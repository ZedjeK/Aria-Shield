//! Mise à jour intégrée, côté appli : une requête vers GitHub au lancement (si le réglage le permet), la pastille
//! bleue, le bandeau et « Voir la mise à jour » quand une version plus récente existe, puis le dialogue de la
//! fenêtre de l'appli (`dialogues/MiseAJour.svelte`), qui télécharge, vérifie et installe seulement sur demande.
//!
//! Une appli occupée (une partie, un calcul) peut refuser la mise à jour : voir
//! [`Appli::empecher_mise_a_jour`](super::Appli::empecher_mise_a_jour).

use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use crate::mises_a_jour::{self, MiseAJour};
use crate::{Dossier, Reglages, identite, journal};
use serde::Serialize;
use serde::de::IgnoredAny;
use tauri::{AppHandle, Emitter, Manager, State};
use ureq::Agent;

use super::{Etat, FENETRE, icone, installation};

/// La mise à jour trouvée au lancement, s'il y en a une.
#[derive(Default)]
pub struct Disponible(Mutex<Option<MiseAJour>>);

impl Disponible {
    fn lire(&self) -> Option<MiseAJour> {
        self.0.lock().ok().and_then(|m| m.clone())
    }
}

/// La fonction de l'appli qui dit si elle est occupée : `Some(raison)` quand une mise à jour doit attendre.
pub(super) type Empechement<A = AppHandle> = Box<dyn Fn(&A) -> Option<String> + Send + Sync>;

/// Ce que dit l'appli quand elle est occupée sans dire pourquoi.
const OCCUPEE: &str = "l'appli est occupée";

/// La fonction enregistrée par [`Appli::empecher_mise_a_jour`](super::Appli::empecher_mise_a_jour), s'il y en a une.
/// Générique pour se tester sans fenêtre ; l'appli la reçoit avec son `AppHandle`.
pub(super) struct Occupation<A = AppHandle>(Option<Empechement<A>>);

impl<A> Occupation<A> {
    pub(super) fn new(empechement: Option<Empechement<A>>) -> Self {
        Self(empechement)
    }

    /// `Ok` si l'appli peut se mettre à jour maintenant (ou si elle n'a rien enregistré) ; sinon le message que le
    /// dialogue de mise à jour affiche tel quel, avec la raison donnée par l'appli.
    fn verifier(&self, app: &A) -> Result<(), String> {
        let Some(raison) = self.0.as_ref().and_then(|occupee| occupee(app)) else {
            return Ok(());
        };
        let raison = raison.trim();
        let raison = if raison.is_empty() { OCCUPEE } else { raison };
        Err(format!("mise à jour impossible pour l'instant : {raison}"))
    }
}

/// Le client HTTPS du socle (`crate::http`), délais bornés.
fn client(delai: Duration) -> Agent {
    crate::http::client(delai)
}

/// Ce que GitHub répond sur la dernière version publiée : son JSON, rien si l'appli n'a encore rien publié, ou
/// pourquoi la réponse manque.
fn lire_reponse(reponse: Result<String, ureq::Error>) -> Result<Option<String>, String> {
    match reponse {
        Ok(json) if serde_json::from_str::<IgnoredAny>(&json).is_err() => {
            Err("la réponse de GitHub est illisible".to_owned())
        }
        Ok(json) => Ok(Some(json)),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        // Le message de Windows, sans le préfixe d'ureq.
        Err(ureq::Error::Io(e)) => Err(e.to_string()),
        Err(e) => Err(e.to_string()),
    }
}

/// Demande à GitHub la dernière version publiée : son JSON, rien si l'appli n'a encore rien publié, ou pourquoi la
/// réponse manque.
fn demander() -> Result<Option<String>, String> {
    let reponse = client(Duration::from_secs(30))
        .get(mises_a_jour::adresse_derniere_release())
        .header("Accept", "application/vnd.github+json")
        .call()
        .and_then(|mut r| r.body_mut().read_to_string());
    lire_reponse(reponse)
}

/// Une recherche qui échoue se note au journal, au lancement comme à la demande.
fn noter_echec(dossier: &Dossier, raison: &str) {
    journal::consigner(
        dossier,
        "mise à jour",
        &format!("recherche impossible : {raison}"),
    );
}

/// Une mise à jour trouvée : gardée, signalée par l'icône et par l'événement `mise-a-jour`.
fn annoncer(app: &AppHandle, maj: MiseAJour) {
    let version = mises_a_jour::ecrire_version(maj.version);
    if let Ok(mut place) = app.state::<Disponible>().0.lock() {
        *place = Some(maj);
    }
    icone::changer(app, |etat| {
        etat.information = Some(format!("mise à jour {version} disponible"));
    });
    let _ = app.emit_to(FENETRE, "mise-a-jour", version);
}

/// Au lancement : vide le dossier de travail, puis, si le réglage le permet, cherche une mise à jour sans bloquer
/// l'appli. Une seule requête vers GitHub ; rien n'est téléchargé. Une recherche qui échoue se note au journal,
/// sans rien montrer : ouvrir l'appli hors ligne n'est pas une erreur.
pub fn chercher_au_lancement(app: &AppHandle, dossier: &Dossier) {
    mises_a_jour::nettoyer(&mises_a_jour::dossier_travail(dossier));
    if !Reglages::charger(dossier).chercher_mises_a_jour {
        return;
    }
    // X.Y.Z, ou X.Y.Z-essai.N : une version d'essai se voit proposer la version publiée qu'elle prépare.
    let Some(actuelle) = mises_a_jour::lire_actuelle(identite::version()) else {
        return;
    };
    let app = app.clone();
    let dossier = dossier.clone();
    std::thread::spawn(move || {
        let json = match demander() {
            Ok(Some(json)) => json,
            Ok(None) => return,
            Err(raison) => {
                noter_echec(&dossier, &raison);
                return;
            }
        };
        if let Some(maj) = mises_a_jour::analyser(&json, actuelle) {
            annoncer(&app, maj);
        }
    });
}

/// « Vérifier maintenant » : la même recherche, à la demande de l'utilisateur, que le réglage du lancement soit coché
/// ou non. Rend la version trouvée, ou rien quand l'appli est à jour ; rien n'est téléchargé.
#[tauri::command(rename = "socle_chercher_mise_a_jour")]
pub async fn chercher_mise_a_jour(
    app: AppHandle,
    etat: State<'_, Etat>,
) -> Result<Option<InfosMiseAJour>, String> {
    let actuelle = mises_a_jour::lire_actuelle(identite::version())
        .ok_or_else(|| "la version de l'appli est illisible".to_owned())?;
    let json = tauri::async_runtime::spawn_blocking(demander)
        .await
        .map_err(|e| format!("la recherche a été interrompue : {e}"))?
        .map_err(|raison| {
            noter_echec(&etat.dossier, &raison);
            format!("recherche impossible : {raison}")
        })?;
    let Some(maj) = json.and_then(|json| mises_a_jour::analyser(&json, actuelle)) else {
        return Ok(None);
    };
    let infos = infos(&maj);
    annoncer(&app, maj);
    Ok(Some(infos))
}

/// Ce que l'interface affiche d'une mise à jour.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfosMiseAJour {
    nom: &'static str,
    actuelle: &'static str,
    pub version: String,
    taille: u64,
}

fn infos(maj: &MiseAJour) -> InfosMiseAJour {
    InfosMiseAJour {
        nom: identite::nom(),
        actuelle: identite::version(),
        version: mises_a_jour::ecrire_version(maj.version),
        taille: maj.paquet.taille,
    }
}

#[tauri::command(rename = "socle_mise_a_jour_disponible")]
pub fn mise_a_jour_disponible(disponible: State<'_, Disponible>) -> Option<InfosMiseAJour> {
    disponible.lire().as_ref().map(infos)
}

/// Montre la mise à jour : la fenêtre de l'appli revient au premier plan et ouvre son dialogue.
pub fn montrer(app: &AppHandle) {
    super::ramener(app);
    let _ = app.emit_to(FENETRE, "aller-a", "mise-a-jour");
}

/// Ouvre la page de la release dans le navigateur : seulement une page du dépôt de l'appli.
#[tauri::command(rename = "socle_voir_notes")]
pub fn voir_notes(disponible: State<'_, Disponible>) -> Result<(), String> {
    let maj = disponible
        .lire()
        .ok_or_else(|| "aucune mise à jour connue".to_owned())?;
    if !maj.page.starts_with(&format!("{}/", mises_a_jour::depot())) {
        return Err("adresse de la page refusée".to_owned());
    }
    Command::new("explorer")
        .arg(&maj.page)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("le navigateur n'a pas pu être ouvert : {e}"))
}

/// Télécharge, vérifie et installe la mise à jour là où tourne l'exe, puis relance l'appli. À la moindre erreur,
/// rien n'a changé et le message dit pourquoi. Une appli occupée (voir
/// [`Appli::empecher_mise_a_jour`](super::Appli::empecher_mise_a_jour)) refuse avant le téléchargement, et de
/// nouveau juste avant l'installation.
#[tauri::command(rename = "socle_installer_mise_a_jour")]
pub async fn installer_mise_a_jour(app: AppHandle) -> Result<(), String> {
    let maj = app
        .state::<Disponible>()
        .lire()
        .ok_or_else(|| "aucune mise à jour connue".to_owned())?;
    let dossier = app.state::<Etat>().dossier.clone();
    let exe = std::env::current_exe().map_err(|e| format!("l'exe de l'appli est introuvable : {e}"))?;
    let appli = app.clone();
    let installe = tauri::async_runtime::spawn_blocking(move || {
        let libre = || appli.state::<Occupation>().verifier(&appli);
        #[cfg(feature = "droits")]
        if dossier.reserve().is_some() && !super::installation::est_eleve() {
            return demander_a_la_copie(&dossier, &libre);
        }
        installer(&maj, &dossier, &exe, &libre)
    })
    .await
    .map_err(|e| format!("mise à jour interrompue : {e}"))??;
    installation::relancer(&app, &installe)
}

/// La mise à jour d'une appli élevée dont l'interface n'a pas les droits : une copie élevée de l'exe la fait, après
/// l'accord de Windows. Une appli devenue occupée pendant ce temps n'est pas relancée.
#[cfg(feature = "droits")]
fn demander_a_la_copie(dossier: &Dossier, libre: &dyn Fn() -> Result<(), String>) -> Result<PathBuf, String> {
    libre()?;
    let reponse =
        super::droits::lancer_la_copie(dossier, super::droits::METTRE_A_JOUR, &serde_json::Value::Null)?;
    let installe = reponse
        .get("installe")
        .and_then(serde_json::Value::as_str)
        .map(PathBuf::from)
        .ok_or_else(|| "réponse illisible de la mise à jour".to_owned())?;
    libre().map_err(|raison| {
        format!("La mise à jour est installée, elle prendra effet au prochain lancement : {raison}")
    })?;
    Ok(installe)
}

/// Dans la copie élevée : cherche elle-même la dernière version publiée et l'installe. Rien de ce que dit
/// l'interface (adresse, version) n'est repris.
#[cfg(feature = "droits")]
pub(super) fn mettre_a_jour_eleve(_demande: &serde_json::Value) -> Result<serde_json::Value, String> {
    let dossier = super::reserver(Dossier::du_profil().map_err(|e| e.to_string())?)?;
    let exe = std::env::current_exe().map_err(|e| format!("l'exe de l'appli est introuvable : {e}"))?;
    let actuelle = mises_a_jour::lire_actuelle(identite::version())
        .ok_or_else(|| "la version de l'appli est illisible".to_owned())?;
    let maj = demander()?
        .and_then(|json| mises_a_jour::analyser(&json, actuelle))
        .ok_or_else(|| "aucune version plus récente n'est publiée".to_owned())?;
    let installe = installer(&maj, &dossier, &exe, &|| Ok(()))?;
    Ok(serde_json::json!({ "installe": installe.to_string_lossy() }))
}

/// `libre` : l'appli peut-elle se mettre à jour maintenant ? Demandé avant le téléchargement, puis juste avant de
/// remplacer l'exe (une partie a pu commencer pendant le téléchargement).
fn installer(
    maj: &MiseAJour,
    dossier: &Dossier,
    exe: &std::path::Path,
    libre: &dyn Fn() -> Result<(), String>,
) -> Result<PathBuf, String> {
    libre()?;
    if !maj
        .paquet
        .adresse
        .starts_with(&mises_a_jour::prefixe_telechargement())
    {
        return Err("adresse de téléchargement refusée : elle n'est pas une release de ce dépôt".to_owned());
    }
    let dossier_exe = exe
        .parent()
        .ok_or_else(|| "le dossier de l'exe est introuvable".to_owned())?;
    // Appli élevée : l'exe remplacé est celui du dossier réservé, jamais une copie laissée ailleurs.
    if dossier.reserve().is_some() && !crate::installation::meme_dossier(dossier_exe, &dossier.programme()) {
        return Err("installe d'abord l'appli : elle ne se met à jour que dans son dossier".to_owned());
    }
    let travail = mises_a_jour::dossier_travail(dossier);
    std::fs::create_dir_all(&travail).map_err(|e| format!("dossier de travail : {e}"))?;
    // Le zip y est vérifié puis décompressé : ce qui est contrôlé doit rester ce qui sera installé.
    if let Some(raison) = super::non_reservee(dossier) {
        return Err(raison);
    }
    let zip = travail.join(&maj.paquet.nom);
    let mut reponse = client(Duration::from_secs(600))
        .get(&maj.paquet.adresse)
        .call()
        .map_err(|e| format!("téléchargement impossible : {e}"))?;
    mises_a_jour::recevoir(
        reponse.body_mut().with_config().limit(maj.paquet.taille).reader(),
        &maj.paquet,
        &zip,
    )
    .map_err(|e| format!("téléchargement refusé : {e}"))?;
    // Refusée après le téléchargement : le zip ne sert plus (le dossier de travail est vidé au lancement, de toute
    // façon).
    if let Err(raison) = libre() {
        let _ = std::fs::remove_file(&zip);
        return Err(raison);
    }
    let versions = dossier.versions();
    let installe = mises_a_jour::installer_zip(&zip, dossier_exe, &versions, &travail).map_err(|e| e.0)?;
    journal::consigner(
        dossier,
        "mise à jour",
        &format!(
            "version {} remplacée par la {} ; l'ancienne est gardée dans les sauvegardes",
            identite::version(),
            mises_a_jour::ecrire_version(maj.version)
        ),
    );
    Ok(installe)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    /// Une appli d'essai, sans fenêtre : occupée ou non, et combien de fois on le lui a demandé.
    #[derive(Default)]
    struct AppliEssai {
        en_partie: AtomicBool,
        demandes: AtomicUsize,
    }

    fn occupation_essai() -> Occupation<AppliEssai> {
        Occupation::new(Some(Box::new(|app: &AppliEssai| {
            app.demandes.fetch_add(1, Ordering::SeqCst);
            app.en_partie
                .load(Ordering::SeqCst)
                .then(|| "une partie est en cours".to_owned())
        })))
    }

    #[test]
    fn un_echec_de_recherche_va_au_journal() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        noter_echec(&dossier, "réseau coupé");
        let journal = std::fs::read_to_string(dossier.journal()).unwrap();
        assert!(
            journal.contains("recherche impossible : réseau coupé"),
            "{journal}"
        );
    }

    #[test]
    fn une_recherche_qui_echoue_dit_pourquoi() {
        // GitHub qui refuse (trop de requêtes), puis un réseau coupé.
        let refus = lire_reponse(Err(ureq::Error::StatusCode(403))).unwrap_err();
        assert!(refus.contains("403"), "{refus}");
        let coupe = std::io::Error::new(std::io::ErrorKind::NotConnected, "réseau coupé");
        let raison = lire_reponse(Err(ureq::Error::Io(coupe))).unwrap_err();
        assert_eq!(raison, "réseau coupé");
        // La page d'un portail de connexion, à la place du JSON.
        assert!(lire_reponse(Ok("<html>Connecte-toi</html>".to_owned())).is_err());
    }

    #[test]
    fn une_appli_qui_n_a_rien_publie_n_est_pas_un_echec() {
        assert_eq!(lire_reponse(Err(ureq::Error::StatusCode(404))), Ok(None));
        assert_eq!(lire_reponse(Ok("{}".to_owned())), Ok(Some("{}".to_owned())));
    }

    #[test]
    fn sans_fonction_rien_ne_change() {
        assert_eq!(
            Occupation::<AppliEssai>::new(None).verifier(&AppliEssai::default()),
            Ok(())
        );
    }

    #[test]
    fn une_appli_libre_se_met_a_jour() {
        let app = AppliEssai::default();
        assert_eq!(occupation_essai().verifier(&app), Ok(()));
        assert_eq!(app.demandes.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn une_appli_occupee_refuse_avec_sa_raison() {
        let app = AppliEssai::default();
        app.en_partie.store(true, Ordering::SeqCst);
        assert_eq!(
            occupation_essai().verifier(&app),
            Err("mise à jour impossible pour l'instant : une partie est en cours".to_owned())
        );
    }

    #[test]
    fn la_fonction_est_redemandee_a_chaque_fois() {
        let occupation = occupation_essai();
        let app = AppliEssai::default();
        assert!(occupation.verifier(&app).is_ok());
        app.en_partie.store(true, Ordering::SeqCst);
        assert!(occupation.verifier(&app).is_err());
        assert_eq!(app.demandes.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn une_raison_vide_est_remplacee() {
        let occupation: Occupation<()> = Occupation::new(Some(Box::new(|()| Some("  ".to_owned()))));
        assert_eq!(
            occupation.verifier(&()),
            Err(format!("mise à jour impossible pour l'instant : {OCCUPEE}"))
        );
    }

    #[test]
    fn une_appli_elevee_ne_met_a_jour_que_son_dossier_reserve() {
        let temp = tempfile::tempdir().unwrap();
        let dossier =
            Dossier::a(temp.path().join("donnees")).avec_programme_reserve(temp.path().join("reserve"));
        let exe = temp.path().join("ailleurs").join("Aria-Essai.exe");
        let maj = MiseAJour {
            version: (9, 9, 9),
            page: String::new(),
            paquet: mises_a_jour::Paquet {
                nom: "Aria-Essai-9.9.9.zip".to_owned(),
                adresse: format!(
                    "{}v9.9.9/Aria-Essai-9.9.9.zip",
                    mises_a_jour::prefixe_telechargement()
                ),
                taille: 1,
                sha256: String::new(),
            },
        };
        let echec = installer(&maj, &dossier, &exe, &|| Ok(())).unwrap_err();
        assert!(echec.starts_with("installe d'abord l'appli"), "{echec}");
        assert!(
            !dossier.travail_mise_a_jour().exists(),
            "rien n'est préparé ni téléchargé"
        );
    }

    #[test]
    fn occupee_l_installation_s_arrete_avant_le_telechargement() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        let exe = temp.path().join("programme").join("Aria-Essai.exe");
        let maj = MiseAJour {
            version: (9, 9, 9),
            page: String::new(),
            paquet: mises_a_jour::Paquet {
                nom: "Aria-Essai-9.9.9.zip".to_owned(),
                // Jamais appelée : le refus vient avant toute requête.
                adresse: "https://exemple.invalid/Aria-Essai-9.9.9.zip".to_owned(),
                taille: 1,
                sha256: String::new(),
            },
        };
        let demandes = AtomicUsize::new(0);
        let occupee = || {
            demandes.fetch_add(1, Ordering::SeqCst);
            Err("mise à jour impossible pour l'instant : un banc tourne".to_owned())
        };
        assert_eq!(
            installer(&maj, &dossier, &exe, &occupee),
            Err("mise à jour impossible pour l'instant : un banc tourne".to_owned())
        );
        assert_eq!(demandes.load(Ordering::SeqCst), 1);
        // Rien n'a été écrit : ni dossier de travail, ni sauvegarde.
        assert!(!dossier.racine().exists());
    }
}
