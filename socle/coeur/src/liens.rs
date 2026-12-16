//! Module « Liens » (fonction `liens`) : ouvrir une page web dans le navigateur de l'utilisateur, seulement en HTTPS
//! et seulement vers un hôte que l'appli déclare (`Appli::liens`) et que sa fiche annonce dans « Connexions
//! sortantes » : les conditions d'un service, la page où créer un jeton, une licence.
//!
//! L'adresse vient de l'interface, qui n'est pas de confiance : elle est vérifiée ici en entier avant d'être donnée au
//! navigateur. Ni identifiant (`nom@`), ni port, ni caractère hors de ceux d'une adresse web ; l'hôte doit être
//! exactement l'un des hôtes déclarés (un sous-domaine se déclare à part).

/// La plus longue adresse acceptée.
pub const LONGUEUR_MAX: usize = 2048;

/// Un hôte déclaré est-il bien formé ? Des lettres minuscules, des chiffres, des tirets et au moins un point, sans
/// point au bord.
#[must_use]
pub fn hote_valide(hote: &str) -> bool {
    !hote.is_empty()
        && hote.len() <= 253
        && hote.contains('.')
        && !hote.starts_with('.')
        && !hote.ends_with('.')
        && !hote.contains("..")
        && hote
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.')
}

/// Vérifie les hôtes que l'appli déclare, au lancement.
///
/// # Errors
/// Le premier hôte mal formé.
pub fn verifier_hotes(hotes: &[&str]) -> Result<(), String> {
    match hotes.iter().find(|h| !hote_valide(h)) {
        Some(mauvais) => Err(format!(
            "Appli::liens : « {mauvais} » n'est pas un hôte (minuscules, chiffres, tirets, au moins un point)"
        )),
        None => Ok(()),
    }
}

/// Les caractères permis dans une adresse : ceux d'une adresse web (RFC 3986), `%` compris, sauf la virgule, qui
/// sépare les options d'`explorer` (une virgule se code `%2C`).
fn caractere_permis(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-._~:/?#[]@!$&'()*+;=%".contains(c)
}

/// L'adresse peut-elle s'ouvrir ? HTTPS, l'un des hôtes déclarés, aucun caractère suspect.
///
/// # Errors
/// La raison du refus, en français.
pub fn verifier_adresse(adresse: &str, hotes: &[&str]) -> Result<(), String> {
    if adresse.len() > LONGUEUR_MAX {
        return Err("adresse trop longue".to_owned());
    }
    if !adresse.chars().all(caractere_permis) {
        return Err("adresse refusée : caractère non permis".to_owned());
    }
    let Some(reste) = adresse
        .get(..8)
        .filter(|debut| debut.eq_ignore_ascii_case("https://"))
        .and_then(|_| adresse.get(8..))
    else {
        return Err("adresse refusée : seules les pages en HTTPS s'ouvrent".to_owned());
    };
    let fin = reste.find(['/', '?', '#']).unwrap_or(reste.len());
    let autorite = reste.get(..fin).unwrap_or_default();
    if autorite.contains('@') || autorite.contains(':') {
        return Err("adresse refusée : ni identifiant ni port".to_owned());
    }
    let hote = autorite.to_ascii_lowercase();
    if hotes.iter().any(|h| *h == hote) {
        Ok(())
    } else {
        Err(format!(
            "adresse refusée : « {hote} » n'est pas un site que l'appli déclare"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOTES: &[&str] = &["huggingface.co", "github.com"];

    #[test]
    fn une_page_https_d_un_hote_declare_s_ouvre() {
        assert!(verifier_adresse("https://huggingface.co/settings/tokens", HOTES).is_ok());
        assert!(verifier_adresse("HTTPS://GitHub.com/ZedjeK?tab=repositories#haut", HOTES).is_ok());
        assert!(verifier_adresse("https://github.com", HOTES).is_ok());
    }

    #[test]
    fn un_autre_schema_ou_un_autre_hote_est_refuse() {
        for adresse in [
            "http://huggingface.co/",
            "file:///C:/Windows/System32/calc.exe",
            "C:\\Windows\\System32\\calc.exe",
            "https://evil.example/",
            "https://huggingface.co.evil.example/",
            "https://evilhuggingface.co/",
            "https://api.github.com/",
            "",
        ] {
            assert!(verifier_adresse(adresse, HOTES).is_err(), "{adresse}");
        }
    }

    #[test]
    fn un_identifiant_un_port_ou_un_caractere_suspect_est_refuse() {
        for adresse in [
            "https://huggingface.co@evil.example/",
            "https://user:mot@huggingface.co/",
            "https://huggingface.co:8443/",
            "https://huggingface.co/a b",
            "https://huggingface.co/\"--arg",
            "https://huggingface.co/\n",
            "https://huggingface.co/é",
            "https://github.com/a,/root,C:",
        ] {
            assert!(verifier_adresse(adresse, HOTES).is_err(), "{adresse:?}");
        }
        let longue = format!("https://github.com/{}", "a".repeat(LONGUEUR_MAX));
        assert!(verifier_adresse(&longue, HOTES).is_err());
    }

    #[test]
    fn les_hotes_declares_se_verifient() {
        assert!(verifier_hotes(&["huggingface.co", "docs.rs", "a-b.example"]).is_ok());
        for mauvais in [
            "",
            "localhost",
            "Huggingface.co",
            ".github.com",
            "github.com.",
            "a..b",
            "https://x.y",
            "x.y/z",
        ] {
            assert!(verifier_hotes(&[mauvais]).is_err(), "{mauvais}");
        }
    }
}
