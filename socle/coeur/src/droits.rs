//! Module « Droits administrateur » (docs/CONTRAT.md, « Modules en option », « Réseau et droits ») : ce qui ne
//! demande pas la fenêtre.
//!
//! L'appli tourne avec les droits de l'utilisateur. Une opération qui exige les droits administrateur est déclarée
//! dans son code, par un nom ; elle est lancée seule, par une copie élevée de l'exe (accord de Windows, UAC), qui
//! fait cette opération et rien d'autre, puis s'arrête.
//!
//! - **Demande et réponse** passent par deux fichiers JSON de `cache\eleve\`. La copie élevée les traite comme des
//!   entrées non fiables : elle vérifie leur emplacement et ne lit que la demande.
//! - **L'exe** est celui de l'appli en cours ; son empreinte, prise au lancement, est vérifiée juste avant
//!   l'élévation : un exe remplacé entre-temps n'est jamais élevé.

use std::path::{Path, PathBuf};

/// L'argument de la copie élevée, suivi du nom de l'opération et des chemins de la demande et de la réponse.
pub const ARGUMENT_OPERATION: &str = "--operation-elevee";

/// Le dossier des demandes et des réponses, dans `cache\`.
pub const DOSSIER_ELEVE: &str = "eleve";

/// Un nom d'opération acceptable : 1 à 48 minuscules, chiffres ou tirets.
pub fn nom_valide(nom: &str) -> bool {
    (1..=48).contains(&nom.len())
        && nom
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// Ce que la copie élevée reçoit en arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lancement {
    pub operation: String,
    pub demande: PathBuf,
    pub reponse: PathBuf,
}

/// Les paramètres de la copie élevée, entre guillemets : un chemin du profil peut contenir des espaces, jamais de
/// guillemet (Windows les refuse dans un nom).
///
/// # Errors
/// Un nom d'opération refusé, ou un chemin qui contient un guillemet.
pub fn parametres(lancement: &Lancement) -> Result<String, String> {
    if !nom_valide(&lancement.operation) {
        return Err(format!("nom d'opération refusé : « {} »", lancement.operation));
    }
    let mut texte = format!("{ARGUMENT_OPERATION} {}", lancement.operation);
    for chemin in [&lancement.demande, &lancement.reponse] {
        let chemin = chemin.display().to_string();
        if chemin.contains('"') {
            return Err(format!("chemin refusé : {chemin}"));
        }
        texte.push_str(&format!(" \"{chemin}\""));
    }
    Ok(texte)
}

/// Lit les arguments de la copie élevée, s'il y en a. Les chemins doivent être des fichiers `.json` de
/// `.Aria-<Nom>\cache\eleve\` : rien d'autre n'est lu ni écrit.
pub fn lancement<I, S>(arguments: I, dossier_donnees: &str) -> Option<Result<Lancement, String>>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let arguments: Vec<String> = arguments.into_iter().map(|a| a.as_ref().to_owned()).collect();
    let position = arguments.iter().position(|a| a == ARGUMENT_OPERATION)?;
    let suite = &arguments[position + 1..];
    let [operation, demande, reponse, ..] = suite else {
        return Some(Err("arguments incomplets".to_owned()));
    };
    if !nom_valide(operation) {
        return Some(Err(format!("nom d'opération refusé : « {operation} »")));
    }
    let (demande, reponse) = (PathBuf::from(demande), PathBuf::from(reponse));
    for chemin in [&demande, &reponse] {
        if !place_acceptee(chemin, dossier_donnees) {
            return Some(Err(format!("emplacement refusé : {}", chemin.display())));
        }
    }
    Some(Ok(Lancement {
        operation: operation.clone(),
        demande,
        reponse,
    }))
}

/// Le chemin est-il un `.json` directement dans `<…>\.Aria-<Nom>\cache\eleve\`, sans `..` ?
fn place_acceptee(chemin: &Path, dossier_donnees: &str) -> bool {
    use std::path::Component;
    if !chemin.is_absolute()
        || chemin
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return false;
    }
    let noms: Vec<String> = chemin
        .components()
        .filter_map(|c| match c {
            Component::Normal(n) => Some(n.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let [.., donnees, cache, eleve, fichier] = noms.as_slice() else {
        return false;
    };
    donnees.eq_ignore_ascii_case(dossier_donnees)
        && cache.eq_ignore_ascii_case(crate::donnees::DOSSIER_CACHE)
        && eleve.eq_ignore_ascii_case(DOSSIER_ELEVE)
        && Path::new(fichier)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemple() -> Lancement {
        let base = if cfg!(windows) {
            PathBuf::from(r"C:\Users\Jean Dupont\.Aria-Atlas\cache\eleve")
        } else {
            PathBuf::from("/home/jean dupont/.Aria-Atlas/cache/eleve")
        };
        Lancement {
            operation: "regler-pare-feu".to_owned(),
            demande: base.join("1-demande.json"),
            reponse: base.join("1-reponse.json"),
        }
    }

    #[test]
    fn aller_retour_des_arguments() {
        let attendu = exemple();
        let texte = parametres(&attendu).unwrap();
        assert!(
            texte.starts_with("--operation-elevee regler-pare-feu \""),
            "{texte}"
        );
        // Ce que Windows donnerait à la copie : les guillemets retirés.
        let arguments = [
            "--operation-elevee".to_owned(),
            attendu.operation.clone(),
            attendu.demande.display().to_string(),
            attendu.reponse.display().to_string(),
        ];
        assert_eq!(lancement(&arguments, ".Aria-Atlas"), Some(Ok(attendu)));
        assert_eq!(lancement(["--silencieux"], ".Aria-Atlas"), None);
    }

    #[test]
    fn emplacements_refuses() {
        let bon = exemple();
        let mut ailleurs = bon.clone();
        ailleurs.demande = PathBuf::from(if cfg!(windows) {
            r"C:\Windows\x.json"
        } else {
            "/etc/x.json"
        });
        let mut remonte = bon.clone();
        remonte.reponse = bon.reponse.parent().unwrap().join("..").join("x.json");
        let mut autre_appli = bon.clone();
        autre_appli.demande = PathBuf::from(
            bon.demande
                .display()
                .to_string()
                .replace(".Aria-Atlas", ".Aria-Autre"),
        );
        let mut pas_json = bon.clone();
        pas_json.demande.set_extension("exe");
        for refuse in [ailleurs, remonte, autre_appli, pas_json] {
            let arguments = [
                "--operation-elevee".to_owned(),
                refuse.operation.clone(),
                refuse.demande.display().to_string(),
                refuse.reponse.display().to_string(),
            ];
            assert!(
                matches!(lancement(&arguments, ".Aria-Atlas"), Some(Err(_))),
                "{refuse:?}"
            );
        }
        assert!(matches!(
            lancement(["--operation-elevee", "x"], ".Aria-Atlas"),
            Some(Err(_))
        ));
    }

    #[test]
    fn noms_d_operation() {
        assert!(nom_valide("regler-pare-feu"));
        for mauvais in ["", "Regler", "a b", "x;y", &"a".repeat(49)] {
            assert!(!nom_valide(mauvais), "{mauvais}");
        }
        let mut lancement = exemple();
        lancement.operation = "a&b".to_owned();
        assert!(parametres(&lancement).is_err());
    }
}
