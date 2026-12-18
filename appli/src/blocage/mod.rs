//! Le blocage des pubs et des traceurs : une liste OISD téléchargée, filtrée, puis traduite en règles pour Unbound.
//! La liste n'est pas signée : seuls des noms de domaine valides en sortent, les domaines dont l'appli a besoin sont
//! retirés, et une liste trop grosse ou trop courte est refusée. Une liste piégée ne peut que bloquer.

pub mod compteur;

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aria_coeur::http;
use serde::{Deserialize, Serialize};

const DOMAINES_MAX: usize = 500_000;
const DOMAINES_MIN: usize = 1_000;
pub const EXCEPTIONS_MAX: usize = 200;
/// La liste pèse environ 1,2 Mo ; au-delà de 20, ce n'est plus elle.
const TELECHARGEMENT_MAX: u64 = 20 * 1024 * 1024;
/// L'âge au-delà duquel la liste se retélécharge.
pub const AGE_MAX: Duration = Duration::from_secs(7 * 24 * 3600);
/// Un nom que la liste bloque toujours : il prouve que le blocage est chargé.
pub const TEMOIN: &str = "blocage.aria-shield-canari.test";
/// Ce que la liste ne peut jamais bloquer : l'appli en a besoin.
const PROTEGES: [&str; 7] = [
    "aria-shield.test",
    "example.com",
    "dnssec-failed.org",
    "ipify.org",
    "torproject.org",
    "oisd.nl",
    "github.com",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Liste {
    #[default]
    Petite,
    Grande,
}

impl Liste {
    #[must_use]
    pub fn adresse(self) -> &'static str {
        match self {
            Self::Petite => "https://small.oisd.nl/domainswild2",
            Self::Grande => "https://big.oisd.nl/domainswild2",
        }
    }
}

/// Un nom de domaine mis en forme (minuscules, sans `*.` ni point final), ou rien.
#[must_use]
pub fn domaine(texte: &str) -> Option<String> {
    let texte = texte.trim().to_lowercase();
    let texte = texte.strip_prefix("*.").unwrap_or(&texte);
    let texte = texte.strip_suffix('.').unwrap_or(texte);
    let etiquette = |e: &str| {
        (1..=63).contains(&e.len())
            && !e.starts_with('-')
            && !e.ends_with('-')
            && e.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_')
    };
    let valide = (3..=253).contains(&texte.len()) && texte.contains('.') && texte.split('.').all(etiquette);
    valide.then(|| texte.to_owned())
}

/// `nom` est-il `zone` ou l'un de ses sous-domaines ?
fn dans(nom: &str, zone: &str) -> bool {
    nom.strip_suffix(zone)
        .is_some_and(|reste| reste.is_empty() || reste.ends_with('.'))
}

fn protege(nom: &str) -> bool {
    PROTEGES.iter().any(|p| dans(nom, p) || dans(p, nom))
}

/// Les domaines d'une liste : les lignes valides, sans les protégées.
///
/// # Errors
/// Trop grosse, ou trop courte pour être entière.
pub fn analyser(texte: &str) -> Result<BTreeSet<String>, String> {
    let mut vus = BTreeSet::new();
    for ligne in texte.lines() {
        let ligne = ligne.trim();
        if ligne.starts_with('#') || ligne.len() > 4096 {
            continue;
        }
        if let Some(d) = domaine(ligne).filter(|d| !protege(d)) {
            vus.insert(d);
            if vus.len() > DOMAINES_MAX {
                return Err(format!("liste trop grosse (plus de {DOMAINES_MAX} domaines)"));
            }
        }
    }
    if vus.len() < DOMAINES_MIN {
        return Err(format!(
            "liste trop petite ({} domaines) : téléchargement incomplet ?",
            vus.len()
        ));
    }
    Ok(vus)
}

/// Les exceptions valides, sans doublon, 200 au plus.
#[must_use]
pub fn exceptions(entrees: &[String]) -> BTreeSet<String> {
    entrees
        .iter()
        .filter_map(|e| domaine(e))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .take(EXCEPTIONS_MAX)
        .collect()
}

/// Les règles pour Unbound, et le nombre de domaines bloqués.
#[must_use]
pub fn regles(domaines: &BTreeSet<String>, permis: &BTreeSet<String>) -> (String, usize) {
    let mut texte = String::from(
        "# Généré par Aria Shield : le fichier est réécrit à chaque mise à jour.\nserver:\nlog-local-actions: yes\n",
    );
    texte.push_str(&format!("local-zone: \"{TEMOIN}.\" always_null\n"));
    for p in permis {
        texte.push_str(&format!("local-zone: \"{p}.\" transparent\n"));
    }
    let mut bloques = 0;
    for d in domaines {
        if protege(d) || permis.iter().any(|p| dans(d, p)) {
            continue;
        }
        texte.push_str(&format!("local-zone: \"{d}.\" always_null\n"));
        bloques += 1;
    }
    (texte, bloques)
}

/// Ce que la liste installée dit d'elle.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Infos {
    pub domaines: usize,
    /// Le dernier téléchargement réussi, en secondes depuis 1970.
    pub maj: u64,
    pub liste: Liste,
}

/// La liste installée dans le dossier réservé.
pub struct Magasin {
    dossier: PathBuf,
}

fn maintenant() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Écrit à côté puis renomme : jamais de règles à moitié écrites.
fn ecrire(chemin: &Path, contenu: &[u8]) -> Result<(), String> {
    let echec = |e: std::io::Error| format!("liste de blocage non écrite : {e}");
    let provisoire = chemin.with_extension("tmp");
    let mut fichier = fs::File::create(&provisoire).map_err(echec)?;
    fichier.write_all(contenu).map_err(echec)?;
    fichier.sync_all().map_err(echec)?;
    drop(fichier);
    fs::rename(&provisoire, chemin).map_err(echec)
}

/// Télécharge la liste par le client HTTPS du socle (TLS et proxy de Windows).
///
/// # Errors
/// Le serveur ne répond pas, répond mal, ou envoie plus que la limite.
pub fn telecharger(liste: Liste) -> Result<String, String> {
    let echec = |e: http::ureq::Error| format!("téléchargement de la liste : {e}");
    let mut reponse = http::client(Duration::from_secs(90))
        .get(liste.adresse())
        .call()
        .map_err(echec)?;
    reponse
        .body_mut()
        .with_config()
        .limit(TELECHARGEMENT_MAX)
        .read_to_string()
        .map_err(echec)
}

impl Magasin {
    #[must_use]
    pub fn new(dossier: &Path) -> Self {
        Self {
            dossier: dossier.to_path_buf(),
        }
    }

    /// Le fichier de règles, s'il y en a un.
    #[must_use]
    pub fn regles(&self) -> Option<PathBuf> {
        let chemin = self.dossier.join("blocage.conf");
        chemin.is_file().then_some(chemin)
    }

    #[must_use]
    pub fn infos(&self) -> Option<Infos> {
        self.regles()?;
        let texte = fs::read(self.dossier.join("blocage.json")).ok()?;
        serde_json::from_slice(&texte).ok()
    }

    /// Faut-il retélécharger : absente, d'une autre liste, ou vieille de plus d'une semaine ?
    #[must_use]
    pub fn perimee(&self, liste: Liste) -> bool {
        self.infos()
            .is_none_or(|i| i.liste != liste || maintenant().saturating_sub(i.maj) > AGE_MAX.as_secs())
    }

    fn installer(
        &self,
        domaines: &BTreeSet<String>,
        permis: &BTreeSet<String>,
        liste: Liste,
        maj: u64,
    ) -> Result<Infos, String> {
        let (texte, bloques) = regles(domaines, permis);
        let retenus = domaines.iter().map(|d| format!("{d}\n")).collect::<String>();
        let infos = Infos {
            domaines: bloques,
            maj,
            liste,
        };
        ecrire(&self.dossier.join("blocage.txt"), retenus.as_bytes())?;
        ecrire(&self.dossier.join("blocage.conf"), texte.as_bytes())?;
        let decrite = serde_json::to_vec(&infos).map_err(|e| format!("liste non décrite : {e}"))?;
        ecrire(&self.dossier.join("blocage.json"), &decrite)?;
        Ok(infos)
    }

    /// Installe la liste donnée par `lire`. Au moindre refus, celle d'avant reste.
    ///
    /// # Errors
    /// Téléchargement ou liste refusés.
    pub fn mettre_a_jour(
        &self,
        liste: Liste,
        permis: &BTreeSet<String>,
        lire: impl FnOnce(Liste) -> Result<String, String>,
    ) -> Result<Infos, String> {
        let domaines = analyser(&lire(liste)?)?;
        self.installer(&domaines, permis, liste, maintenant())
    }

    /// Refait les règles de la liste déjà là, avec d'autres exceptions.
    ///
    /// # Errors
    /// Aucune liste installée, ou écriture refusée.
    pub fn refaire(&self, permis: &BTreeSet<String>) -> Result<Infos, String> {
        let avant = self
            .infos()
            .ok_or_else(|| "aucune liste téléchargée".to_owned())?;
        let texte = fs::read_to_string(self.dossier.join("blocage.txt"))
            .map_err(|_| "aucune liste téléchargée".to_owned())?;
        let domaines = analyser(&texte)?;
        self.installer(&domaines, permis, avant.liste, avant.maj)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn liste_de(n: usize) -> String {
        let lignes: String = (0..n).map(|i| format!("pub{i}.exemple.net\n")).collect();
        format!("# commentaire\n\n{lignes}")
    }

    fn textes(entrees: &[&str]) -> Vec<String> {
        entrees.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn un_domaine_est_mis_en_forme_ou_refuse() {
        assert_eq!(
            domaine(" *.Pub.Exemple.NET. "),
            Some("pub.exemple.net".to_owned())
        );
        for faux in [
            "",
            "a",
            "sans-point",
            "-a.fr",
            "a-.fr",
            "a b.fr",
            "a..fr",
            "é.fr",
            "x\".fr",
        ] {
            assert_eq!(domaine(faux), None, "{faux}");
        }
    }

    #[test]
    fn la_liste_garde_les_domaines_et_ecarte_les_proteges() {
        let texte = format!(
            "{}github.com\napi.github.com\n0.0.0.0 x\nPUB1.exemple.net\nnl\n",
            liste_de(1_000)
        );
        let lus = analyser(&texte).unwrap();
        assert_eq!(lus.len(), 1_000);
        assert!(!lus.contains("github.com") && !lus.contains("api.github.com"));
    }

    #[test]
    fn une_liste_trop_courte_est_refusee() {
        assert!(analyser(&liste_de(999)).unwrap_err().contains("trop petite"));
    }

    #[test]
    fn les_regles_bloquent_sauf_les_exceptions_et_leurs_sous_domaines() {
        let domaines: BTreeSet<String> = ["a.fr", "b.fr", "x.b.fr", "ab.fr", "oisd.nl"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let permis = exceptions(&textes(&["b.fr", "B.FR", "pas un domaine"]));
        assert_eq!(permis.len(), 1);
        let (texte, bloques) = regles(&domaines, &permis);
        assert_eq!(bloques, 2);
        assert!(texte.contains("local-zone: \"a.fr.\" always_null"));
        assert!(texte.contains("local-zone: \"ab.fr.\" always_null"));
        assert!(texte.contains("local-zone: \"b.fr.\" transparent"));
        assert!(!texte.contains("x.b.fr") && !texte.contains("oisd.nl."));
        assert!(texte.contains(TEMOIN));
    }

    #[test]
    fn deux_cents_exceptions_au_plus() {
        let beaucoup: Vec<String> = (0..300).map(|i| format!("e{i}.fr")).collect();
        assert_eq!(exceptions(&beaucoup).len(), EXCEPTIONS_MAX);
    }

    #[test]
    fn la_mise_a_jour_installe_puis_se_refait_avec_des_exceptions() {
        let temp = tempfile::tempdir().unwrap();
        let magasin = Magasin::new(temp.path());
        assert!(magasin.regles().is_none() && magasin.perimee(Liste::Petite));
        assert!(magasin.refaire(&BTreeSet::new()).is_err());
        let infos = magasin
            .mettre_a_jour(Liste::Petite, &BTreeSet::new(), |_| Ok(liste_de(1_200)))
            .unwrap();
        assert_eq!(infos.domaines, 1_200);
        assert!(!magasin.perimee(Liste::Petite));
        assert!(magasin.perimee(Liste::Grande), "une autre liste se retélécharge");
        let refaite = magasin
            .refaire(&exceptions(&textes(&["pub7.exemple.net"])))
            .unwrap();
        assert_eq!(refaite.domaines, 1_199);
        assert_eq!(refaite.maj, infos.maj);
    }

    #[test]
    fn un_telechargement_rate_garde_l_ancienne_liste() {
        let temp = tempfile::tempdir().unwrap();
        let magasin = Magasin::new(temp.path());
        let permis = BTreeSet::new();
        magasin
            .mettre_a_jour(Liste::Grande, &permis, |l| {
                assert_eq!(l.adresse(), "https://big.oisd.nl/domainswild2");
                Ok(liste_de(1_000))
            })
            .unwrap();
        let avant = magasin.infos().unwrap();
        for resultat in [Err("réseau".to_owned()), Ok("trop.court\n".to_owned())] {
            assert!(
                magasin
                    .mettre_a_jour(Liste::Petite, &permis, |_| resultat.clone())
                    .is_err()
            );
            assert_eq!(magasin.infos().unwrap(), avant);
        }
    }
}
