//! Le téléchargement vérifié (décision 0009, contrat « Modules en option ») : une source épinglée en HTTPS, la taille
//! et l'empreinte SHA-256 connues d'avance, contrôlées avant tout usage, et la reprise d'un téléchargement coupé. Le
//! fichier n'apparaît sous son nom qu'une fois vérifié ; avant, il s'appelle `<nom>.partiel`.
//!
//! **Source à compte** ([`telecharger_avec_jeton`]) : le jeton de l'utilisateur (un modèle réservé de Hugging Face)
//! part en en-tête `Authorization`, seulement vers l'hôte déclaré avec lui. Une redirection vers un autre hôte (le
//! stockage où le fichier vit vraiment, avec une adresse signée et temporaire) est suivie sans le jeton : `ureq` le
//! retire lui-même (`RedirectAuthHeaders::SameHost`). Le jeton n'apparaît ni dans un message d'erreur ni au journal.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};
use ureq::Agent;
use ureq::config::RedirectAuthHeaders;

use crate::http;

/// Ce qu'on attend d'un téléchargement : d'où, combien d'octets, et quelle empreinte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attendu {
    /// L'adresse, en HTTPS seulement, annoncée dans la fiche de l'appli.
    pub adresse: String,
    pub taille: u64,
    /// L'empreinte SHA-256, en hexadécimal.
    pub sha256: String,
}

/// Le jeton d'une source à compte : l'hôte qui le reçoit, et sa valeur (lue dans `secrets\`, jamais écrite ailleurs).
#[derive(Clone, PartialEq, Eq)]
pub struct Jeton {
    /// L'hôte exact qui reçoit le jeton (`huggingface.co`) ; aucun autre ne le voit.
    pub hote: String,
    /// La valeur, envoyée en `Authorization: Bearer …`.
    pub valeur: String,
}

impl std::fmt::Debug for Jeton {
    // La valeur ne s'écrit jamais, même dans un message de débogage.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Jeton")
            .field("hote", &self.hote)
            .field("valeur", &"…")
            .finish()
    }
}

/// L'hôte d'une adresse HTTPS, en minuscules ; rien si l'adresse n'est pas en HTTPS ou porte un identifiant.
fn hote_de(adresse: &str) -> Option<String> {
    let reste = adresse
        .get(..8)
        .filter(|debut| debut.eq_ignore_ascii_case("https://"))
        .and_then(|_| adresse.get(8..))?;
    let fin = reste.find(['/', '?', '#']).unwrap_or(reste.len());
    let autorite = reste.get(..fin)?;
    if autorite.contains('@') {
        return None;
    }
    let hote = autorite
        .split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    (!hote.is_empty()).then_some(hote)
}

/// Le jeton peut-il partir vers cette adresse ? Seulement en HTTPS, vers son hôte exactement, et avec une valeur qui
/// tient dans un en-tête.
fn verifier_jeton(adresse: &str, jeton: &Jeton) -> Result<(), String> {
    if jeton.valeur.is_empty() || jeton.valeur.chars().any(|c| c.is_control() || c == ' ') {
        return Err(
            "jeton refusé : vide, ou avec des caractères qui n'ont rien à faire dans un jeton".to_owned(),
        );
    }
    match hote_de(adresse) {
        Some(hote) if hote == jeton.hote.to_ascii_lowercase() => Ok(()),
        _ => Err(format!(
            "le jeton ne part que vers {} en HTTPS : adresse refusée",
            jeton.hote
        )),
    }
}

/// Le fichier partiel d'un téléchargement vers `cible`.
pub fn partiel(cible: &Path) -> PathBuf {
    let mut nom = cible.as_os_str().to_owned();
    nom.push(".partiel");
    PathBuf::from(nom)
}

/// Vérifie la taille et l'empreinte d'un fichier.
///
/// # Errors
/// Le fichier ne se lit pas, ou n'est pas celui attendu.
pub fn verifier(fichier: &Path, attendu: &Attendu) -> Result<(), String> {
    let taille = fs::metadata(fichier)
        .map_err(|e| format!("{} : {e}", fichier.display()))?
        .len();
    if taille != attendu.taille {
        return Err(format!("taille {taille} au lieu de {}", attendu.taille));
    }
    let mut empreinte = Sha256::new();
    let mut lecture = File::open(fichier).map_err(|e| e.to_string())?;
    let mut tampon = vec![0u8; 256 * 1024];
    loop {
        let lu = lecture.read(&mut tampon).map_err(|e| e.to_string())?;
        if lu == 0 {
            break;
        }
        empreinte.update(&tampon[..lu]);
    }
    let obtenue = hexa(&empreinte.finalize());
    if !obtenue.eq_ignore_ascii_case(attendu.sha256.trim()) {
        return Err(format!(
            "empreinte {obtenue} au lieu de {}",
            attendu.sha256.trim()
        ));
    }
    Ok(())
}

/// Des octets en hexadécimal minuscule.
fn hexa(octets: &[u8]) -> String {
    octets.iter().map(|o| format!("{o:02x}")).collect()
}

/// Le client HTTPS du socle ; la connexion seule est bornée, un gros fichier pouvant prendre longtemps. Le jeton
/// éventuel ne suit une redirection que vers le même hôte, en HTTPS.
fn client() -> Agent {
    http::configuration()
        .timeout_connect(Some(Duration::from_secs(30)))
        .redirect_auth_headers(RedirectAuthHeaders::SameHost)
        .build()
        .into()
}

/// Télécharge `attendu` vers `cible`, en reprenant un `.partiel` laissé par un téléchargement coupé. `avancer` reçoit
/// les octets reçus et le total ; `annulee` est lue entre deux morceaux, et une annulation garde le partiel pour une
/// reprise. Le fichier n'est renommé en `cible` qu'une fois sa taille et son empreinte vérifiées.
///
/// # Errors
/// Adresse hors HTTPS, réponse refusée, annulation, fichier trop long, ou fichier différent de celui attendu (le
/// partiel est alors effacé : il ne servirait à rien de le reprendre).
pub fn telecharger(
    attendu: &Attendu,
    cible: &Path,
    avancer: impl FnMut(u64, u64),
    annulee: impl Fn() -> bool,
) -> Result<(), String> {
    telecharger_par(attendu, None, cible, avancer, annulee)
}

/// Comme [`telecharger`], depuis une source à compte : le jeton part vers `jeton.hote` seulement. L'adresse doit être
/// sur cet hôte, en HTTPS ; une redirection vers un autre hôte se suit sans le jeton.
///
/// # Errors
/// Celles de [`telecharger`], et une adresse qui n'est pas sur l'hôte du jeton.
pub fn telecharger_avec_jeton(
    attendu: &Attendu,
    jeton: &Jeton,
    cible: &Path,
    avancer: impl FnMut(u64, u64),
    annulee: impl Fn() -> bool,
) -> Result<(), String> {
    verifier_jeton(&attendu.adresse, jeton)?;
    telecharger_par(attendu, Some(jeton), cible, avancer, annulee)
}

fn telecharger_par(
    attendu: &Attendu,
    jeton: Option<&Jeton>,
    cible: &Path,
    mut avancer: impl FnMut(u64, u64),
    annulee: impl Fn() -> bool,
) -> Result<(), String> {
    if !attendu.adresse.starts_with("https://") {
        return Err(format!("adresse refusée, HTTPS seulement : {}", attendu.adresse));
    }
    if let Some(dossier) = cible.parent() {
        fs::create_dir_all(dossier).map_err(|e| format!("{} : {e}", dossier.display()))?;
    }
    let partiel = partiel(cible);
    let deja = fs::metadata(&partiel).map(|m| m.len()).unwrap_or(0);
    let deja = if deja >= attendu.taille { 0 } else { deja };
    let mut requete = client().get(&attendu.adresse);
    if deja > 0 {
        requete = requete.header("Range", format!("bytes={deja}-"));
    }
    if let Some(jeton) = jeton {
        requete = requete.header("Authorization", format!("Bearer {}", jeton.valeur));
    }
    let mut reponse = requete
        .call()
        .map_err(|e| format!("téléchargement impossible : {e}"))?;
    // 206 : le serveur reprend où on en était ; sinon il renvoie tout, et le partiel repart de zéro.
    let reprise = deja > 0 && reponse.status().as_u16() == 206;
    let mut sortie = OpenOptions::new()
        .create(true)
        .write(true)
        .append(reprise)
        .truncate(!reprise)
        .open(&partiel)
        .map_err(|e| format!("{} : {e}", partiel.display()))?;
    let mut recu = if reprise { deja } else { 0 };
    let mut flux = reponse.body_mut().as_reader();
    let mut tampon = vec![0u8; 256 * 1024];
    loop {
        if annulee() {
            return Err("téléchargement annulé ; il reprendra où il en était".to_owned());
        }
        let lu = flux
            .read(&mut tampon)
            .map_err(|e| format!("téléchargement coupé : {e}"))?;
        if lu == 0 {
            break;
        }
        recu += lu as u64;
        if recu > attendu.taille {
            drop(sortie);
            let _ = fs::remove_file(&partiel);
            return Err("le serveur envoie plus que la taille annoncée : fichier refusé".to_owned());
        }
        sortie.write_all(&tampon[..lu]).map_err(|e| e.to_string())?;
        avancer(recu, attendu.taille);
    }
    sortie.sync_all().map_err(|e| e.to_string())?;
    drop(sortie);
    if let Err(e) = verifier(&partiel, attendu) {
        let _ = fs::remove_file(&partiel);
        return Err(format!("fichier refusé : {e}"));
    }
    fs::rename(&partiel, cible).map_err(|e| format!("{} : {e}", cible.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_verification_regarde_la_taille_et_l_empreinte() {
        let temp = tempfile::tempdir().unwrap();
        let fichier = temp.path().join("m.gguf");
        fs::write(&fichier, "poids").unwrap();
        let sha = hexa(&Sha256::digest(b"poids"));
        let attendu = Attendu {
            adresse: "https://exemple.invalid/m.gguf".to_owned(),
            taille: 5,
            sha256: sha.to_uppercase(),
        };
        verifier(&fichier, &attendu).unwrap();
        assert!(
            verifier(
                &fichier,
                &Attendu {
                    taille: 6,
                    ..attendu.clone()
                }
            )
            .is_err()
        );
        assert!(
            verifier(
                &fichier,
                &Attendu {
                    sha256: "0".repeat(64),
                    ..attendu
                }
            )
            .is_err()
        );
    }

    #[test]
    fn une_adresse_hors_https_est_refusee() {
        let temp = tempfile::tempdir().unwrap();
        let attendu = Attendu {
            adresse: "http://exemple.invalid/m.gguf".to_owned(),
            taille: 1,
            sha256: "0".repeat(64),
        };
        let erreur = telecharger(&attendu, &temp.path().join("m"), |_, _| {}, || false).unwrap_err();
        assert!(erreur.contains("HTTPS"), "{erreur}");
    }

    fn jeton(valeur: &str) -> Jeton {
        Jeton {
            hote: "huggingface.co".to_owned(),
            valeur: valeur.to_owned(),
        }
    }

    #[test]
    fn le_jeton_ne_part_que_vers_son_hote_en_https() {
        let bon = jeton("hf_abc123");
        assert!(verifier_jeton("https://huggingface.co/org/modele/resolve/main/m.gguf", &bon).is_ok());
        assert!(verifier_jeton("https://HuggingFace.co/m", &bon).is_ok());
        for adresse in [
            "http://huggingface.co/m",
            "https://cdn-lfs.huggingface.co/m",
            "https://huggingface.co.evil.example/m",
            "https://huggingface.co@evil.example/m",
            "https://evil.example/huggingface.co/m",
        ] {
            assert!(verifier_jeton(adresse, &bon).is_err(), "{adresse}");
        }
    }

    #[test]
    fn un_jeton_vide_ou_qui_casserait_l_en_tete_est_refuse() {
        for valeur in ["", "hf_abc\r\nX-Autre: 1", "hf abc", "hf_abc\n"] {
            assert!(
                verifier_jeton("https://huggingface.co/m", &jeton(valeur)).is_err(),
                "{valeur:?}"
            );
        }
    }

    #[test]
    fn la_valeur_du_jeton_ne_s_ecrit_jamais() {
        let texte = format!("{:?}", jeton("hf_secret_123"));
        assert!(!texte.contains("hf_secret_123"), "{texte}");
        assert!(texte.contains("huggingface.co"), "{texte}");
        let erreur = verifier_jeton("https://evil.example/m", &jeton("hf_secret_123")).unwrap_err();
        assert!(!erreur.contains("hf_secret_123"), "{erreur}");
    }

    #[test]
    fn un_telechargement_avec_jeton_vers_un_autre_hote_ne_part_pas() {
        let temp = tempfile::tempdir().unwrap();
        let attendu = Attendu {
            adresse: "https://evil.example/m.gguf".to_owned(),
            taille: 1,
            sha256: "0".repeat(64),
        };
        let erreur = telecharger_avec_jeton(
            &attendu,
            &jeton("hf_abc"),
            &temp.path().join("m"),
            |_, _| {},
            || false,
        )
        .unwrap_err();
        assert!(erreur.contains("huggingface.co"), "{erreur}");
        assert!(!partiel(&temp.path().join("m")).exists());
    }

    #[test]
    fn le_partiel_porte_son_nom() {
        assert!(partiel(Path::new("modeles/m.gguf")).ends_with("m.gguf.partiel"));
    }
}
