//! Reprise des réglages des versions 0.9 à 0.12 (docs/FICHE.md). Le socle copie le dossier de données, puis appelle
//! [`reprendre`] sur la copie : ce module ne lit que la copie et n'écrit que `reglages.json`. Le bilan finit au
//! journal : aucune valeur choisie par l'utilisateur (nom de domaine, profil) n'y va.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use aria_coeur::reprise::Bilan;
use aria_coeur::secrets::{Coffre, Dpapi};

use crate::blocage::{self, Liste};
use crate::reprise_profils;
use aria_coeur::{Dossier, Reglages, Vitesse, donnees};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// La taille au plus d'un ancien `reglages.json` : celle que la 0.12 acceptait.
const TAILLE_MAX: u64 = 64 * 1024;
/// Le nombre d'exceptions au blocage que la 0.12 gardait au plus.
const EXCEPTIONS_MAX: usize = blocage::EXCEPTIONS_MAX;
/// L'installation de Tor Browser, au même endroit que dans la 0.12. La reprise la laisse sur place : la copier
/// doublerait des centaines de Mo, et un Tor resté ouvert reporterait toute la reprise.
pub const DOSSIER_TOR: &str = "TorBrowser";

/// La dernière protection choisie, réactivée au lancement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protection {
    #[default]
    Aucune,
    Dns,
    Discret,
}

/// Les réglages propres à Aria Shield, sous la clé `appli` de `reglages.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReglagesShield {
    pub reprise: bool,
    pub derniere: Protection,
    pub blocage_pubs: bool,
    pub liste_blocage: Liste,
    pub exceptions: Vec<String>,
    pub verrou_demarrage: bool,
}

impl Default for ReglagesShield {
    fn default() -> Self {
        Self {
            reprise: true,
            derniere: Protection::Aucune,
            blocage_pubs: false,
            liste_blocage: Liste::Petite,
            exceptions: Vec::new(),
            verrou_demarrage: false,
        }
    }
}

/// Ce qu'une ancienne version des réglages donne.
#[derive(Debug, Default)]
struct Conversion {
    socle: Reglages,
    appli: ReglagesShield,
    repris: Vec<String>,
    non_repris: Vec<String>,
}

impl Conversion {
    /// Lit `cle` dans `objet` avec `lecture`, et note sous `nom` ce qui est repris ou non. Une clé absente ne se dit
    /// pas : le réglage par défaut suffit.
    fn champ<T>(
        &mut self,
        objet: &Map<String, Value>,
        cle: &str,
        nom: &str,
        lecture: impl Fn(&Value) -> Option<T>,
    ) -> Option<T> {
        let valeur = objet.get(cle)?;
        let lu = lecture(valeur);
        match lu {
            Some(_) => self.repris.push(nom.to_owned()),
            None => self
                .non_repris
                .push(format!("{nom} : valeur illisible, réglage par défaut")),
        }
        lu
    }
}

/// Les exceptions de l'ancienne version ; le booléen dit si toutes ont été gardées.
fn exceptions(valeur: &Value) -> Option<(Vec<String>, bool)> {
    let entrees = valeur.as_array()?;
    let mut liste: Vec<String> = entrees
        .iter()
        .filter_map(|e| e.as_str().and_then(blocage::domaine))
        .collect();
    let toutes = liste.len() == entrees.len();
    liste.sort();
    liste.dedup();
    let completes = toutes && liste.len() <= EXCEPTIONS_MAX;
    liste.truncate(EXCEPTIONS_MAX);
    Some((liste, completes))
}

/// Le réglage du fond qui montre autant de paquets qu'en comptait la 0.12 : un élément en vaut 2,2
/// (interface\src\couloirs.ts).
fn elements(paquets: &Value) -> Option<i64> {
    let paquets = paquets.as_i64()?.clamp(0, 1000);
    Some(((paquets * 10 + 11) / 22).clamp(1, 12))
}

/// Convertit le texte d'un `reglages.json` d'avant le socle. `Ok(None)` : il est déjà au format du socle.
///
/// # Errors
/// Le texte n'est pas un objet JSON.
fn convertir(texte: &str) -> Result<Option<Conversion>, &'static str> {
    let valeur: Value = serde_json::from_str(texte).map_err(|_| "fichier illisible")?;
    let objet = valeur.as_object().ok_or("fichier illisible")?;
    if objet.contains_key("format") {
        return Ok(None);
    }
    let mut c = Conversion::default();

    if let Some(v) = c.champ(objet, "reprise", "réactivation au lancement", Value::as_bool) {
        c.appli.reprise = v;
    }
    let protection = |v: &Value| match v.as_str()? {
        "aucune" => Some(Protection::Aucune),
        "dns" => Some(Protection::Dns),
        "discret" => Some(Protection::Discret),
        _ => None,
    };
    if let Some(v) = c.champ(objet, "derniere", "dernière protection", protection) {
        c.appli.derniere = v;
    }
    if let Some(v) = c.champ(objet, "notifications", "notifications", Value::as_bool) {
        c.socle.notifications = v;
    }
    let versions = "recherche des nouvelles versions";
    if let Some(v) = c.champ(objet, "verifier-versions", versions, Value::as_bool) {
        c.socle.chercher_mises_a_jour = v;
    }
    if let Some(v) = c.champ(objet, "blocage-pubs", "blocage des pubs", Value::as_bool) {
        c.appli.blocage_pubs = v;
    }
    let liste = |v: &Value| match v.as_str()? {
        "small" => Some(Liste::Petite),
        "big" => Some(Liste::Grande),
        _ => None,
    };
    if let Some(v) = c.champ(objet, "liste-blocage", "liste de blocage", liste) {
        c.appli.liste_blocage = v;
    }
    if let Some((v, completes)) = c.champ(objet, "exceptions", "exceptions au blocage", exceptions) {
        c.appli.exceptions = v;
        if !completes {
            c.non_repris.push(
                "exceptions au blocage : les entrées en trop ou qui ne sont pas des noms de domaine sont écartées"
                    .to_owned(),
            );
        }
    }
    // Le verrou ne se reprend pas : « Démarrer avec Windows » est à cocher de nouveau, et sans lui le PC redémarrerait
    // sans Internet ni Aria pour le rouvrir.
    if objet.get("verrou-demarrage").and_then(Value::as_bool) == Some(true) {
        c.non_repris.push(
            "verrou au démarrage : à cocher de nouveau dans les Paramètres, après « Démarrer avec Windows ». Si celui \
             de la 0.12 coupe Internet, lance Aria-Shield.exe --deverrouiller"
                .to_owned(),
        );
    }

    if let Some(fond) = objet.get("fond").and_then(Value::as_object) {
        if let Some(v) = c.champ(fond, "actif", "fond animé", Value::as_bool) {
            c.socle.fond.actif = v;
        }
        let vitesse = |v: &Value| match v.as_str()? {
            "lente" => Some(Vitesse::Lente),
            "normale" => Some(Vitesse::Normale),
            "rapide" => Some(Vitesse::Rapide),
            _ => None,
        };
        if let Some(v) = c.champ(fond, "vitesse", "vitesse du fond", vitesse) {
            c.socle.fond.vitesse = v;
        }
        if let Some(v) = c.champ(fond, "minimum", "fond : moins de paquets", elements) {
            c.socle.fond.minimum = v;
        }
        if let Some(v) = c.champ(fond, "maximum", "fond : plus de paquets", elements) {
            c.socle.fond.maximum = v;
        }
    }
    Ok(Some(c))
}

/// Le texte d'un fichier d'au plus [`TAILLE_MAX`] octets ; `Ok(None)` s'il n'existe pas.
fn lire_borne(fichier: &Path) -> Result<Option<String>, &'static str> {
    let ouvert = match File::open(fichier) {
        Ok(ouvert) => ouvert,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("fichier illisible"),
    };
    let mut texte = String::new();
    ouvert
        .take(TAILLE_MAX + 1)
        .read_to_string(&mut texte)
        .map_err(|_| "fichier illisible")?;
    if texte.len() as u64 > TAILLE_MAX {
        return Err("fichier trop gros");
    }
    Ok(Some(texte))
}

/// Écrit les réglages convertis. Pas par `Reglages::enregistrer`, qui noterait au journal chaque valeur changée,
/// exceptions comprises.
fn ecrire(conversion: &mut Conversion, dossier: &Dossier) -> Result<(), String> {
    conversion.socle.regler_l_appli(&conversion.appli)?;
    let texte = conversion.socle.vers_json().map_err(|e| e.to_string())?;
    donnees::ecrire_entier(&dossier.reglages(), texte.as_bytes()).map_err(|e| e.to_string())
}

fn reprendre_avec(copie: &Path, dossier: &Dossier, bilan: &mut Bilan, demarrait_avec_windows: bool) {
    match lire_borne(&copie.join("reglages.json")).and_then(|lu| lu.as_deref().map_or(Ok(None), convertir)) {
        Ok(None) => {}
        Err(raison) => bilan
            .non_repris
            .push(format!("réglages : {raison}, réglages par défaut")),
        Ok(Some(mut conversion)) => match ecrire(&mut conversion, dossier) {
            Ok(()) => {
                bilan.repris.append(&mut conversion.repris);
                bilan.non_repris.append(&mut conversion.non_repris);
            }
            Err(e) => bilan.non_repris.push(format!("réglages : {e}")),
        },
    }
    reprise_profils::reprendre(
        copie,
        dossier,
        &Coffre::du_dossier(dossier, &Dpapi),
        bilan,
        reprise_profils::dechiffrer,
    );
    if dossier.racine().join(DOSSIER_TOR).is_dir() {
        bilan
            .repris
            .push("Tor Browser, à sa place, avec son profil".to_owned());
    }
    if demarrait_avec_windows {
        bilan
            .non_repris
            .push("« Démarrer avec Windows » : à cocher de nouveau dans les Paramètres".to_owned());
    }
}

/// La reprise, donnée au socle (`Appli::reprendre`).
pub fn reprendre(copie: &Path, dossier: &Dossier, bilan: &mut Bilan) {
    reprendre_avec(copie, dossier, bilan, crate::ancienne::copie_installee());
}

/// Les réglages propres tels qu'ils sont enregistrés ; un champ illisible reprend sa valeur par défaut.
#[must_use]
pub fn lire(dossier: &Dossier) -> ReglagesShield {
    let appli: Map<String, Value> = Reglages::charger(dossier).de_l_appli();
    let defaut = ReglagesShield::default();
    let champ = |cle: &str| appli.get(cle).cloned().unwrap_or(Value::Null);
    ReglagesShield {
        reprise: serde_json::from_value(champ("reprise")).unwrap_or(defaut.reprise),
        derniere: serde_json::from_value(champ("derniere")).unwrap_or(defaut.derniere),
        blocage_pubs: serde_json::from_value(champ("blocagePubs")).unwrap_or(defaut.blocage_pubs),
        liste_blocage: serde_json::from_value(champ("listeBlocage")).unwrap_or(defaut.liste_blocage),
        exceptions: serde_json::from_value(champ("exceptions")).unwrap_or(defaut.exceptions),
        verrou_demarrage: serde_json::from_value(champ("verrouDemarrage")).unwrap_or(defaut.verrou_demarrage),
    }
}

/// Change les réglages propres par `changer`, sans toucher aux autres clés (le carnet des profils).
///
/// # Errors
/// L'écriture échoue.
pub fn modifier(
    dossier: &Dossier,
    changer: impl FnOnce(&mut ReglagesShield),
) -> Result<ReglagesShield, String> {
    let mut lus = lire(dossier);
    changer(&mut lus);
    let echec = |e: String| format!("réglage non enregistré : {e}");
    let mut reglages = Reglages::charger(dossier);
    let mut appli: Map<String, Value> = reglages.de_l_appli();
    let Value::Object(nouveaux) = serde_json::to_value(&lus).map_err(|e| echec(e.to_string()))? else {
        return Err(echec("forme inattendue".to_owned()));
    };
    appli.extend(nouveaux);
    reglages.regler_l_appli(&appli).map_err(echec)?;
    reglages.enregistrer(dossier).map_err(|e| echec(e.to_string()))?;
    Ok(lus)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le fichier qu'écrit la 0.12.1, toutes ses clés changées.
    const COMPLET: &str = r#"{
  "reprise": false, "derniere": "discret", "notifications": false, "verifier-versions": false,
  "blocage-pubs": true, "liste-blocage": "big", "exceptions": ["exemple.fr", "Sous.Domaine.org"],
  "fond": {"actif": false, "vitesse": "lente", "minimum": 12, "maximum": 30}, "verrou-demarrage": true
}"#;

    fn converti(texte: &str) -> Conversion {
        convertir(texte).unwrap().unwrap()
    }

    struct Temporaire(std::path::PathBuf);

    impl Temporaire {
        fn neuf(nom: &str) -> Self {
            let chemin = std::env::temp_dir().join(format!("aria-shield-{nom}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&chemin);
            std::fs::create_dir_all(chemin.join("copie")).unwrap();
            Self(chemin)
        }
    }

    impl Drop for Temporaire {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn les_reglages_de_la_0_12_sont_repris_sauf_le_verrou() {
        let c = converti(COMPLET);
        assert!(!c.socle.notifications);
        assert!(!c.socle.chercher_mises_a_jour);
        assert!(!c.socle.fond.actif);
        assert_eq!(c.socle.fond.vitesse, Vitesse::Lente);
        assert_eq!(
            c.appli,
            ReglagesShield {
                reprise: false,
                derniere: Protection::Discret,
                blocage_pubs: true,
                liste_blocage: Liste::Grande,
                exceptions: vec!["exemple.fr".to_owned(), "sous.domaine.org".to_owned()],
                verrou_demarrage: false,
            }
        );
        assert!(c.non_repris.iter().any(|l| l.starts_with("verrou au démarrage")));
        // 12 paquets donnent 5 éléments ; 30 dépassent le maximum du socle.
        assert_eq!((c.socle.fond.minimum, c.socle.fond.maximum), (5, 12));
        assert_eq!(c.repris.len(), 11);
    }

    #[test]
    fn un_champ_illisible_reprend_son_defaut_sans_emporter_les_autres() {
        let c = converti(r#"{"reprise": "oui", "derniere": "tout", "blocage-pubs": true}"#);
        assert!(c.appli.reprise);
        assert_eq!(c.appli.derniere, Protection::Aucune);
        assert!(c.appli.blocage_pubs);
        assert_eq!(c.non_repris.len(), 2);
    }

    #[test]
    fn le_bilan_ne_dit_aucun_domaine() {
        let c = converti(r#"{"exceptions": ["secret.exemple.fr", "pas un domaine"]}"#);
        assert_eq!(c.appli.exceptions, vec!["secret.exemple.fr".to_owned()]);
        let bilan = c.repris.iter().chain(&c.non_repris).cloned().collect::<String>();
        assert!(
            !bilan.contains("secret") && !bilan.contains("pas un domaine"),
            "{bilan}"
        );
        assert_eq!(c.non_repris.len(), 1);
    }

    #[test]
    fn les_exceptions_sont_bornees_et_les_faux_domaines_ecartes() {
        let beaucoup: Vec<String> = (0..300).map(|n| format!("d{n}.fr")).collect();
        let texte = serde_json::json!({ "exceptions": beaucoup }).to_string();
        assert_eq!(converti(&texte).appli.exceptions.len(), EXCEPTIONS_MAX);
        for faux in [
            "",
            "fr",
            "a..fr",
            "-a.fr",
            "a-.fr",
            "a b.fr",
            "é.fr",
            "http://a.fr",
        ] {
            assert_eq!(blocage::domaine(faux), None, "{faux}");
        }
        assert_eq!(
            blocage::domaine("*.Pub.Exemple.FR."),
            Some("pub.exemple.fr".to_owned())
        );
    }

    #[test]
    fn un_fichier_deja_au_format_du_socle_ne_se_convertit_pas() {
        assert!(convertir(r#"{"format": 1}"#).unwrap().is_none());
        assert!(convertir("pas du json").is_err());
        assert!(convertir("[1]").is_err());
    }

    #[test]
    fn la_reprise_ecrit_le_nouveau_format_et_dit_ce_qui_reste() {
        let temp = Temporaire::neuf("reprise");
        let copie = temp.0.join("copie");
        std::fs::write(copie.join("reglages.json"), COMPLET).unwrap();
        std::fs::write(copie.join("vpn-profiles.bin"), b"chiffre").unwrap();
        let dossier = Dossier::a(&temp.0);
        std::fs::create_dir(dossier.racine().join(DOSSIER_TOR)).unwrap();
        let mut bilan = Bilan::default();

        reprendre_avec(&copie, &dossier, &mut bilan, true);

        let ecrit: Value =
            serde_json::from_str(&std::fs::read_to_string(dossier.reglages()).unwrap()).unwrap();
        assert_eq!(ecrit["format"], 1);
        assert_eq!(ecrit["notifications"], false);
        assert_eq!(ecrit["appli"]["derniere"], "discret");
        assert_eq!(ecrit["appli"]["listeBlocage"], "grande");
        assert_eq!(ecrit["appli"]["verrouDemarrage"], false);
        assert!(bilan.repris.iter().any(|l| l.starts_with("Tor Browser")));
        assert!(bilan.non_repris.iter().any(|l| l.starts_with("profils VPN")));
        assert!(
            bilan
                .non_repris
                .iter()
                .any(|l| l.contains("Démarrer avec Windows"))
        );
        // La copie n'est pas touchée.
        assert_eq!(
            std::fs::read_to_string(copie.join("reglages.json")).unwrap(),
            COMPLET
        );
    }

    #[test]
    fn des_reglages_abimes_se_refusent_ou_se_lisent_sans_paniquer() {
        crate::alea::abimer(COMPLET.as_bytes(), 5_000, |abime| {
            if let Ok(Some(c)) = convertir(&String::from_utf8_lossy(abime)) {
                assert!(c.appli.exceptions.iter().all(|e| blocage::domaine(e).is_some()));
            }
        });
    }

    #[test]
    fn sans_ancienne_version_rien_ne_s_ecrit() {
        let temp = Temporaire::neuf("neuve");
        let dossier = Dossier::a(&temp.0);
        let mut bilan = Bilan::default();

        reprendre_avec(&temp.0.join("copie"), &dossier, &mut bilan, false);

        assert!(bilan.repris.is_empty() && bilan.non_repris.is_empty());
        assert!(!dossier.reglages().exists());
    }

    #[test]
    fn un_fichier_trop_gros_est_refuse() {
        let temp = Temporaire::neuf("gros");
        let fichier = temp.0.join("copie").join("reglages.json");
        std::fs::write(&fichier, " ".repeat(65 * 1024)).unwrap();
        assert!(lire_borne(&fichier).is_err());
    }
}
