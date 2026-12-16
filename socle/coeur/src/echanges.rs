//! Module « Échanges entre applis » (docs/CONTRAT.md, « Modules en option » et « Service local ») : un petit service
//! HTTP sur la boucle locale, et de quoi appeler celui d'une autre appli. Sans dépendance : la bibliothèque
//! standard suffit pour ce qu'il fait.
//!
//! - **Adresse** : `127.0.0.1` seulement ; le port fixe de l'appli (`docs/PORTS.md`), ou un port libre choisi par
//!   Windows s'il est pris (décision 0011).
//! - **Annonce** : port, jeton et numéro de processus dans `%USERPROFILE%\.Aria\echanges\<Nom>.json`, retirés à la
//!   fermeture.
//! - **Chaque requête** : `POST /v1/<échange>`, `Host` égal à l'adresse du service, aucun `Origin` (un navigateur en
//!   envoie toujours un), `Authorization: Bearer <jeton>`, corps JSON d'un mégaoctet au plus. Aucun GET, aucun CORS.
//! - **Lecture par défaut** : un échange qui modifie (`Genre::Action`) passe d'abord par l'accord de l'utilisateur
//!   dans l'appli. L'appli appelante se nomme (`X-Aria-Appli`), mais rien ne le prouve : l'accord le dit.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::donnees;

/// Le dossier des annonces, dans le dossier commun.
pub const DOSSIER_ANNONCES: &str = "echanges";

/// Le plus gros corps accepté, en octets.
pub const CORPS_MAX: usize = 1024 * 1024;

/// L'en-tête le plus long accepté, en octets.
const ENTETE_MAX: usize = 16 * 1024;

/// Le temps laissé à une requête pour arriver, ou à une réponse pour partir.
const DELAI: Duration = Duration::from_secs(10);

/// Ce que fait un échange : lire (sans accord), ou agir (avec l'accord de l'utilisateur).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Genre {
    Lecture,
    Action,
}

/// Un échange que l'appli propose aux autres, déclaré par `Appli::echanges`.
#[derive(Debug, Clone, Copy)]
pub struct Echange {
    /// Le nom de l'échange, dans l'adresse : minuscules, chiffres, tirets.
    pub nom: &'static str,
    /// Ce qu'il fait, tel que la demande d'accord le montre (« Ajouter une note »).
    pub description: &'static str,
    pub genre: Genre,
    /// La demande en JSON (entrée non fiable, à valider), la réponse en JSON ou un message d'erreur.
    pub faire: fn(&Value) -> Result<Value, String>,
}

/// Un nom d'échange ou d'appli acceptable dans une adresse : 1 à 48 lettres, chiffres ou tirets.
pub fn nom_valide(nom: &str) -> bool {
    (1..=48).contains(&nom.len()) && nom.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

/// L'accord de l'utilisateur pour une action : appli qui se nomme, échange, demande ; `true` s'il accepte.
pub type Accord = Arc<dyn Fn(&str, &Echange, &Value) -> bool + Send + Sync>;

/// Une requête lue sur la connexion.
#[derive(Debug, Clone, Default)]
pub struct Requete {
    pub methode: String,
    pub chemin: String,
    /// Noms en minuscules.
    pub entetes: HashMap<String, String>,
    pub corps: Vec<u8>,
}

/// Une réponse : son code HTTP et son corps JSON.
#[derive(Debug, Clone, PartialEq)]
pub struct Reponse {
    pub code: u16,
    pub corps: Value,
}

impl Reponse {
    fn erreur(code: u16, texte: &str) -> Self {
        Self {
            code,
            corps: json!({ "erreur": texte }),
        }
    }
}

/// Deux textes égaux, comparés en temps constant (le jeton ne se devine pas octet par octet).
fn egaux(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0_u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Traite une requête : toutes les vérifications du contrat, puis l'échange. Sans réseau : se teste tel quel.
pub fn traiter(requete: &Requete, port: u16, jeton: &str, echanges: &[Echange], accord: &Accord) -> Reponse {
    if requete.methode != "POST" {
        return Reponse::erreur(405, "seul POST est accepté");
    }
    let hote = requete
        .entetes
        .get("host")
        .map(String::as_str)
        .unwrap_or_default();
    if hote != format!("127.0.0.1:{port}") && hote != format!("localhost:{port}") {
        return Reponse::erreur(421, "hôte refusé");
    }
    if requete.entetes.contains_key("origin") {
        return Reponse::erreur(403, "requête de navigateur refusée");
    }
    let attendu = format!("Bearer {jeton}");
    let donne = requete
        .entetes
        .get("authorization")
        .map(String::as_str)
        .unwrap_or_default();
    if !egaux(donne.as_bytes(), attendu.as_bytes()) {
        return Reponse::erreur(401, "jeton absent ou faux");
    }
    let Some(nom) = requete.chemin.strip_prefix("/v1/").filter(|n| nom_valide(n)) else {
        return Reponse::erreur(404, "adresse inconnue");
    };
    let Some(echange) = echanges.iter().find(|e| e.nom == nom) else {
        return Reponse::erreur(404, "échange inconnu");
    };
    let type_json = requete.entetes.get("content-type").is_some_and(|t| {
        t.split(';')
            .next()
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json"))
    });
    if !type_json {
        return Reponse::erreur(415, "corps JSON attendu");
    }
    let Ok(demande) = serde_json::from_slice::<Value>(&requete.corps) else {
        return Reponse::erreur(400, "corps JSON illisible");
    };
    let appelant = requete
        .entetes
        .get("x-aria-appli")
        .filter(|n| nom_valide(n))
        .map_or("une appli inconnue", String::as_str);
    if echange.genre == Genre::Action && !accord(appelant, echange, &demande) {
        return Reponse::erreur(403, "refusé par l'utilisateur");
    }
    match (echange.faire)(&demande) {
        Ok(valeur) => Reponse {
            code: 200,
            corps: json!({ "ok": valeur }),
        },
        Err(e) => Reponse::erreur(422, &e),
    }
}

/// Lit une requête HTTP/1.1 : ligne de requête, en-têtes, corps de `Content-Length` octets ; tailles bornées.
///
/// # Errors
/// Une requête mal formée ou trop grande.
pub fn lire_requete(flux: impl Read) -> io::Result<Requete> {
    let invalide = |texte: &str| io::Error::new(io::ErrorKind::InvalidData, texte.to_owned());
    let mut lecteur = BufReader::new(flux.take((ENTETE_MAX + CORPS_MAX) as u64));
    let mut lu = 0;
    let mut ligne = String::new();
    let mut lire_ligne = |ligne: &mut String| -> io::Result<()> {
        ligne.clear();
        lu += lecteur.read_line(ligne)?;
        if lu > ENTETE_MAX {
            return Err(invalide("en-tête trop long"));
        }
        Ok(())
    };
    lire_ligne(&mut ligne)?;
    let mut morceaux = ligne.split_whitespace();
    let (Some(methode), Some(chemin), Some(_version)) = (morceaux.next(), morceaux.next(), morceaux.next())
    else {
        return Err(invalide("ligne de requête illisible"));
    };
    let mut requete = Requete {
        methode: methode.to_owned(),
        chemin: chemin.to_owned(),
        ..Requete::default()
    };
    loop {
        lire_ligne(&mut ligne)?;
        let entete = ligne.trim_end_matches(['\r', '\n']);
        if entete.is_empty() {
            break;
        }
        let (nom, valeur) = entete
            .split_once(':')
            .ok_or_else(|| invalide("en-tête illisible"))?;
        requete
            .entetes
            .insert(nom.trim().to_ascii_lowercase(), valeur.trim().to_owned());
    }
    drop(lire_ligne);
    let longueur: usize = match requete.entetes.get("content-length") {
        None => 0,
        Some(n) => n.parse().map_err(|_| invalide("Content-Length illisible"))?,
    };
    if longueur > CORPS_MAX {
        return Err(invalide("corps trop grand"));
    }
    requete.corps = vec![0; longueur];
    lecteur.read_exact(&mut requete.corps)?;
    Ok(requete)
}

fn ecrire_reponse(mut flux: impl Write, reponse: &Reponse) -> io::Result<()> {
    let corps = serde_json::to_vec(&reponse.corps).unwrap_or_default();
    let raison = match reponse.code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        415 => "Unsupported Media Type",
        421 => "Misdirected Request",
        _ => "Unprocessable Content",
    };
    write!(
        flux,
        "HTTP/1.1 {} {raison}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\
         Cache-Control: no-store\r\n\r\n",
        reponse.code,
        corps.len()
    )?;
    flux.write_all(&corps)?;
    flux.flush()
}

/// Un jeton tiré au hasard par le système : 32 octets, en hexadécimal.
///
/// # Errors
/// Le générateur du système est indisponible.
pub fn tirer_jeton() -> io::Result<String> {
    let mut octets = [0_u8; 32];
    hasard::remplir(&mut octets)?;
    Ok(octets.iter().map(|o| format!("{o:02x}")).collect())
}

mod hasard {
    use std::io;

    #[cfg(windows)]
    #[allow(unsafe_code)]
    pub fn remplir(octets: &mut [u8]) -> io::Result<()> {
        use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
        // SAFETY : le générateur du système remplit le tampon fourni, de la taille du tampon.
        unsafe { BCryptGenRandom(None, octets, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
            .ok()
            .map_err(io::Error::other)
    }

    #[cfg(not(windows))]
    pub fn remplir(octets: &mut [u8]) -> io::Result<()> {
        use std::io::Read;
        std::fs::File::open("/dev/urandom")?.read_exact(octets)
    }
}

/// Ce qu'une appli annonce aux autres dans le dossier commun.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Annonce {
    pub port: u16,
    pub jeton: String,
    pub processus: u32,
}

/// Le fichier d'annonce d'une appli : `<commun>\echanges\<Nom>.json`.
pub fn fichier_annonce(commun: &Path, nom_appli: &str) -> PathBuf {
    commun.join(DOSSIER_ANNONCES).join(format!("{nom_appli}.json"))
}

/// Le service en marche : son port, son jeton, et de quoi l'arrêter.
pub struct Service {
    pub port: u16,
    pub jeton: String,
    pub port_fixe: bool,
    arret: Arc<AtomicBool>,
    annonce: Option<PathBuf>,
}

impl Service {
    /// Écoute sur `127.0.0.1:<port_prefere>`, ou sur un port libre s'il est pris, et sert chaque connexion sur son
    /// propre fil.
    ///
    /// # Errors
    /// Aucun port n'a pu être ouvert, ou le jeton n'a pas pu être tiré.
    pub fn demarrer(port_prefere: u16, echanges: Vec<Echange>, accord: Accord) -> io::Result<Self> {
        let jeton = tirer_jeton()?;
        let (ecoute, port_fixe) = match TcpListener::bind((Ipv4Addr::LOCALHOST, port_prefere)) {
            Ok(ecoute) => (ecoute, port_prefere != 0),
            Err(_) => (TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?, false),
        };
        let port = ecoute.local_addr()?.port();
        let arret = Arc::new(AtomicBool::new(false));
        let (fin, cle) = (arret.clone(), jeton.clone());
        let echanges: Arc<[Echange]> = echanges.into();
        std::thread::spawn(move || {
            for connexion in ecoute.incoming() {
                if fin.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(connexion) = connexion else { continue };
                let (cle, echanges, accord) = (cle.clone(), echanges.clone(), accord.clone());
                std::thread::spawn(move || servir(connexion, port, &cle, &echanges, &accord));
            }
        });
        Ok(Self {
            port,
            jeton,
            port_fixe,
            arret,
            annonce: None,
        })
    }

    /// Annonce le service aux autres applis.
    ///
    /// # Errors
    /// Le fichier d'annonce ne s'écrit pas.
    pub fn annoncer(&mut self, commun: &Path, nom_appli: &str) -> io::Result<()> {
        let chemin = fichier_annonce(commun, nom_appli);
        let annonce = Annonce {
            port: self.port,
            jeton: self.jeton.clone(),
            processus: std::process::id(),
        };
        let texte = serde_json::to_vec_pretty(&annonce).map_err(io::Error::other)?;
        donnees::ecrire_entier(&chemin, &texte).map_err(io::Error::other)?;
        self.annonce = Some(chemin);
        Ok(())
    }

    /// Arrête le service et retire son annonce, si c'est toujours la sienne.
    pub fn arreter(&mut self) {
        self.arret.store(true, Ordering::SeqCst);
        // Débloque l'attente de connexion pour que le fil voie l'arrêt.
        let _ = TcpStream::connect_timeout(
            &SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)),
            Duration::from_millis(200),
        );
        if let Some(chemin) = self.annonce.take() {
            let a_nous = std::fs::read(&chemin)
                .ok()
                .and_then(|t| serde_json::from_slice::<Annonce>(&t).ok())
                .is_some_and(|a| a.processus == std::process::id());
            if a_nous {
                let _ = std::fs::remove_file(chemin);
            }
        }
    }
}

fn servir(connexion: TcpStream, port: u16, jeton: &str, echanges: &[Echange], accord: &Accord) {
    let _ = connexion.set_read_timeout(Some(DELAI));
    let _ = connexion.set_write_timeout(Some(DELAI));
    let reponse = match lire_requete(&connexion) {
        Ok(requete) => traiter(&requete, port, jeton, echanges, accord),
        Err(_) => Reponse::erreur(400, "requête illisible"),
    };
    let _ = ecrire_reponse(&connexion, &reponse);
}

/// Appelle l'échange `echange` de l'appli `cible` (son nom sans « Aria », `Atlas`), d'après son annonce dans le
/// dossier commun. `appelant` est le nom de l'appli qui appelle, montré dans la demande d'accord.
///
/// # Errors
/// L'appli n'est pas lancée (pas d'annonce, ou plus de service), refuse, ou répond une erreur : le message est à
/// montrer tel quel.
pub fn appeler(
    commun: &Path,
    cible: &str,
    echange: &str,
    demande: &Value,
    appelant: &str,
) -> Result<Value, String> {
    if !nom_valide(cible) || !nom_valide(echange) {
        return Err("nom d'appli ou d'échange refusé".to_owned());
    }
    let texte = std::fs::read(fichier_annonce(commun, cible))
        .map_err(|_| format!("Aria {cible} n'est pas lancée"))?;
    let annonce: Annonce =
        serde_json::from_slice(&texte).map_err(|_| format!("annonce d'Aria {cible} illisible"))?;
    let adresse = SocketAddr::from((Ipv4Addr::LOCALHOST, annonce.port));
    let mut connexion = TcpStream::connect_timeout(&adresse, Duration::from_secs(3))
        .map_err(|_| format!("Aria {cible} ne répond pas (est-elle lancée ?)"))?;
    // Le temps qu'un utilisateur donne son accord à une action.
    let _ = connexion.set_read_timeout(Some(Duration::from_secs(90)));
    let _ = connexion.set_write_timeout(Some(DELAI));
    let corps = serde_json::to_vec(demande).map_err(|e| e.to_string())?;
    let entete = format!(
        "POST /v1/{echange} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nX-Aria-Appli: {}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        annonce.port,
        annonce.jeton,
        if nom_valide(appelant) {
            appelant
        } else {
            "inconnue"
        },
        corps.len()
    );
    connexion
        .write_all(entete.as_bytes())
        .and_then(|()| connexion.write_all(&corps))
        .map_err(|e| format!("envoi à Aria {cible} impossible : {e}"))?;
    let mut lecteur = BufReader::new(connexion.take((ENTETE_MAX + CORPS_MAX) as u64));
    let mut ligne = String::new();
    lecteur.read_line(&mut ligne).map_err(|e| e.to_string())?;
    loop {
        let mut entete = String::new();
        let lus = lecteur.read_line(&mut entete).map_err(|e| e.to_string())?;
        if lus == 0 || entete.trim().is_empty() {
            break;
        }
    }
    let mut reste = Vec::new();
    lecteur.read_to_end(&mut reste).map_err(|e| e.to_string())?;
    let valeur: Value =
        serde_json::from_slice(&reste).map_err(|_| format!("réponse d'Aria {cible} illisible"))?;
    if let Some(ok) = valeur.get("ok") {
        return Ok(ok.clone());
    }
    Err(valeur.get("erreur").and_then(Value::as_str).map_or_else(
        || format!("réponse d'Aria {cible} illisible"),
        |e| format!("Aria {cible} : {e}"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lire_note(demande: &Value) -> Result<Value, String> {
        Ok(json!({ "titre": demande.get("id").cloned().unwrap_or(Value::Null) }))
    }

    fn ajouter_note(_demande: &Value) -> Result<Value, String> {
        Ok(json!("ajoutée"))
    }

    const ECHANGES: [Echange; 2] = [
        Echange {
            nom: "lire-note",
            description: "Lire une note",
            genre: Genre::Lecture,
            faire: lire_note,
        },
        Echange {
            nom: "ajouter-note",
            description: "Ajouter une note",
            genre: Genre::Action,
            faire: ajouter_note,
        },
    ];

    fn requete(chemin: &str, entetes: &[(&str, &str)], corps: &str) -> Requete {
        Requete {
            methode: "POST".to_owned(),
            chemin: chemin.to_owned(),
            entetes: entetes
                .iter()
                .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
                .collect(),
            corps: corps.as_bytes().to_vec(),
        }
    }

    fn bonne(chemin: &str) -> Requete {
        requete(
            chemin,
            &[
                ("host", "127.0.0.1:8500"),
                ("authorization", "Bearer abc"),
                ("content-type", "application/json"),
                ("x-aria-appli", "Atlas"),
            ],
            r#"{"id": 3}"#,
        )
    }

    fn accord(reponse: bool) -> Accord {
        Arc::new(move |_, _, _| reponse)
    }

    #[test]
    fn une_lecture_passe_sans_accord() {
        let r = traiter(&bonne("/v1/lire-note"), 8500, "abc", &ECHANGES, &accord(false));
        assert_eq!(
            r,
            Reponse {
                code: 200,
                corps: json!({ "ok": { "titre": 3 } })
            }
        );
    }

    #[test]
    fn une_action_attend_l_accord() {
        let refusee = traiter(&bonne("/v1/ajouter-note"), 8500, "abc", &ECHANGES, &accord(false));
        assert_eq!(refusee.code, 403);
        let vu = Arc::new(std::sync::Mutex::new(String::new()));
        let note = vu.clone();
        let accord: Accord = Arc::new(move |appelant, echange, _| {
            *note.lock().unwrap() = format!("{appelant} / {}", echange.description);
            true
        });
        assert_eq!(
            traiter(&bonne("/v1/ajouter-note"), 8500, "abc", &ECHANGES, &accord).code,
            200
        );
        assert_eq!(*vu.lock().unwrap(), "Atlas / Ajouter une note");
    }

    #[test]
    fn les_controles_du_contrat() {
        let cas: Vec<(Requete, u16)> = vec![
            (
                {
                    let mut r = bonne("/v1/lire-note");
                    r.methode = "GET".into();
                    r
                },
                405,
            ),
            (
                {
                    let mut r = bonne("/v1/lire-note");
                    r.entetes.insert("host".into(), "evil.test:8500".into());
                    r
                },
                421,
            ),
            (
                {
                    let mut r = bonne("/v1/lire-note");
                    r.entetes.insert("host".into(), "127.0.0.1:9999".into());
                    r
                },
                421,
            ),
            (
                {
                    let mut r = bonne("/v1/lire-note");
                    r.entetes.insert("origin".into(), "null".into());
                    r
                },
                403,
            ),
            (
                {
                    let mut r = bonne("/v1/lire-note");
                    r.entetes.remove("authorization");
                    r
                },
                401,
            ),
            (
                {
                    let mut r = bonne("/v1/lire-note");
                    r.entetes.insert("authorization".into(), "Bearer abd".into());
                    r
                },
                401,
            ),
            (bonne("/v1/../x"), 404),
            (bonne("/v1/inconnu"), 404),
            (
                {
                    let mut r = bonne("/v1/lire-note");
                    r.entetes.insert("content-type".into(), "text/plain".into());
                    r
                },
                415,
            ),
            (
                {
                    let mut r = bonne("/v1/lire-note");
                    r.corps = b"{".to_vec();
                    r
                },
                400,
            ),
        ];
        for (requete, code) in cas {
            let r = traiter(&requete, 8500, "abc", &ECHANGES, &accord(true));
            assert_eq!(r.code, code, "{requete:?}");
        }
        let localhost = {
            let mut r = bonne("/v1/lire-note");
            r.entetes.insert("host".into(), "localhost:8500".into());
            r
        };
        assert_eq!(
            traiter(&localhost, 8500, "abc", &ECHANGES, &accord(true)).code,
            200
        );
    }

    #[test]
    fn la_lecture_http_est_bornee() {
        let texte = "POST /v1/x HTTP/1.1\r\nHost: 127.0.0.1:1\r\nContent-Length: 2\r\n\r\n{}";
        let r = lire_requete(texte.as_bytes()).unwrap();
        assert_eq!(
            (r.methode.as_str(), r.chemin.as_str(), r.corps.as_slice()),
            ("POST", "/v1/x", b"{}".as_slice())
        );
        let trop = format!("POST / HTTP/1.1\r\nContent-Length: {}\r\n\r\n", CORPS_MAX + 1);
        assert!(lire_requete(trop.as_bytes()).is_err());
        let long = format!("POST / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(ENTETE_MAX));
        assert!(lire_requete(long.as_bytes()).is_err());
        assert!(lire_requete("n'importe quoi\r\n\r\n".as_bytes()).is_err());
    }

    #[test]
    fn jeton_tire_au_hasard() {
        let (a, b) = (tirer_jeton().unwrap(), tirer_jeton().unwrap());
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
    }

    #[test]
    fn aller_retour_par_le_reseau() {
        let commun = tempfile::tempdir().unwrap();
        let mut service = Service::demarrer(0, ECHANGES.to_vec(), accord(true)).unwrap();
        service.annoncer(commun.path(), "Notes").unwrap();
        assert_eq!(
            appeler(commun.path(), "Notes", "lire-note", &json!({ "id": 7 }), "Atlas"),
            Ok(json!({ "titre": 7 }))
        );
        assert!(
            appeler(commun.path(), "Notes", "inconnu", &json!({}), "Atlas")
                .unwrap_err()
                .contains("inconnu")
        );
        assert!(
            appeler(commun.path(), "Autre", "lire-note", &json!({}), "Atlas")
                .unwrap_err()
                .contains("pas lancée")
        );
        service.arreter();
        assert!(!fichier_annonce(commun.path(), "Notes").exists());
    }

    #[test]
    fn port_pris_puis_port_libre() {
        let occupe = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let pris = occupe.local_addr().unwrap().port();
        let mut service = Service::demarrer(pris, ECHANGES.to_vec(), accord(true)).unwrap();
        assert!(!service.port_fixe);
        assert_ne!(service.port, pris);
        service.arreter();
    }
}
