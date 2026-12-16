//! `journal.json`, dans le dossier de données : les 500 dernières opérations, de la plus ancienne à la plus récente.
//! Jamais de secret dans un bilan.

use std::fs;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::BorrowedFormatItem;
use time::macros::format_description;

use crate::{Dossier, donnees};

/// La forme d'une date du journal : `2026-11-21T19:05:00+01:00` (RFC 3339 à la seconde, décalage toujours chiffré,
/// `+00:00` en UTC).
const FORME_DATE: &[BorrowedFormatItem<'static>] = format_description!(
    "[year]-[month]-[day]T[hour]:[minute]:[second][offset_hour sign:mandatory]:[offset_minute]"
);

/// Le nom sous lequel un journal illisible est gardé.
const ILLISIBLE: &str = "journal.illisible.json";

/// Le plus d'opérations gardées.
pub const OPERATIONS_MAX: usize = 500;

/// Une opération du journal : quand, quoi, et son bilan en une ligne.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    /// Date et heure locales, avec leur décalage (`2026-11-21T19:05:00+01:00`).
    pub date: String,
    /// Le genre d'opération : « lancement », « réglages », « sauvegarde »…
    #[serde(rename = "type")]
    pub genre: String,
    /// Ce qui s'est passé, en une ligne.
    pub bilan: String,
}

/// Deux écritures du journal en même temps n'en perdent aucune.
static VERROU: Mutex<()> = Mutex::new(());

/// Ajoute une opération au journal. Ne renvoie pas d'erreur : un journal qui ne s'écrit pas ne doit pas faire
/// échouer l'opération elle-même.
pub fn consigner(dossier: &Dossier, genre: &str, bilan: &str) {
    consigner_a(dossier, genre, bilan, crate::maintenant());
}

/// [`consigner`], à une date donnée (tests).
pub fn consigner_a(dossier: &Dossier, genre: &str, bilan: &str, quand: OffsetDateTime) {
    let _verrou = VERROU.lock().unwrap_or_else(PoisonError::into_inner);
    ajouter(dossier, genre, bilan, quand);
}

/// [`consigner`], sans attendre : rien si le journal est déjà en cours d'écriture. Pour le crochet de panique
/// (`plantage`), qui peut partir au milieu d'une écriture du journal, sur le même fil : attendre le verrou le
/// bloquerait pour toujours. Rend `true` si l'opération est écrite (ou du moins tentée).
pub(crate) fn consigner_si_libre(dossier: &Dossier, genre: &str, bilan: &str) -> bool {
    ecrire_si_libre(&VERROU, dossier, genre, bilan)
}

/// [`consigner_si_libre`], avec un verrou donné : un test y met le sien, que les autres tests ne prennent jamais.
pub(crate) fn ecrire_si_libre(verrou: &Mutex<()>, dossier: &Dossier, genre: &str, bilan: &str) -> bool {
    let _verrou = match verrou.try_lock() {
        Ok(verrou) => verrou,
        // Un fil a paniqué en écrivant : le journal reste lisible, on écrit quand même.
        Err(std::sync::TryLockError::Poisoned(empoisonne)) => empoisonne.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return false,
    };
    ajouter(dossier, genre, bilan, crate::maintenant());
    true
}

/// Ajoute une opération au journal ; le verrou est déjà pris.
fn ajouter(dossier: &Dossier, genre: &str, bilan: &str, quand: OffsetDateTime) {
    garder_l_illisible(dossier);
    let mut operations = lire(dossier);
    operations.push(Operation {
        // La forme ne demande que des champs qu'une date a toujours : le formatage ne peut pas échouer.
        date: quand.format(FORME_DATE).unwrap_or_default(),
        genre: genre.to_owned(),
        bilan: bilan.to_owned(),
    });
    if operations.len() > OPERATIONS_MAX {
        operations.drain(..operations.len() - OPERATIONS_MAX);
    }
    if let Ok(texte) = serde_json::to_string_pretty(&operations) {
        // Dossier en lecture seule, fichier verrouillé : l'opération a eu lieu quand même.
        let _ = donnees::ecrire_entier(&dossier.journal(), texte.as_bytes());
    }
}

/// Un journal qui ne se lit pas (abîmé, ou d'une ancienne version dans un autre format) est mis de côté avant que le
/// journal reparte de zéro. Le premier gardé n'est jamais remplacé : c'est celui de l'ancienne version.
fn garder_l_illisible(dossier: &Dossier) {
    let journal = dossier.journal();
    let Ok(octets) = fs::read(&journal) else {
        return;
    };
    if serde_json::from_slice::<Vec<Operation>>(&octets).is_ok() {
        return;
    }
    let cote = journal.with_file_name(ILLISIBLE);
    if !cote.exists() {
        // Fichier verrouillé ou dossier en lecture seule : l'écriture qui suit échouera de même.
        let _ = fs::rename(&journal, cote);
    }
}

/// Opérations enregistrées, de la plus ancienne à la plus récente ; aucune si le fichier est absent ou illisible.
pub fn lire(dossier: &Dossier) -> Vec<Operation> {
    fs::read_to_string(dossier.journal())
        .ok()
        .and_then(|texte| serde_json::from_str(&texte).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_journal_en_cours_d_ecriture_n_est_pas_attendu_par_le_crochet_de_panique() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        let verrou = Mutex::new(());
        // Avec le verrou déjà pris (une écriture en cours), rien n'attend et rien n'est écrit.
        let pris = verrou.lock().unwrap();
        assert!(!ecrire_si_libre(&verrou, &dossier, "plantage", "pris"));
        drop(pris);
        assert!(lire(&dossier).is_empty());
        assert!(ecrire_si_libre(&verrou, &dossier, "plantage", "libre"));
        assert_eq!(lire(&dossier).len(), 1);
    }

    #[test]
    fn un_fil_mort_en_ecrivant_n_empeche_pas_le_crochet_de_panique_d_ecrire() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        let verrou = Mutex::new(());
        std::thread::scope(|portee| {
            let mort = portee.spawn(|| {
                let _pris = verrou.lock().unwrap();
                panic!("panique voulue par le test");
            });
            assert!(mort.join().is_err());
        });
        assert!(verrou.is_poisoned());
        assert!(ecrire_si_libre(
            &verrou,
            &dossier,
            "plantage",
            "après une panique"
        ));
        assert_eq!(lire(&dossier).len(), 1);
    }

    #[test]
    fn consigner_ajoute_a_la_fin() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        consigner(&dossier, "lancement", "premier");
        consigner(&dossier, "réglages", "second");
        let ops = lire(&dossier);
        assert_eq!(ops.len(), 2);
        assert_eq!(
            (ops[0].genre.as_str(), ops[1].bilan.as_str()),
            ("lancement", "second")
        );
    }

    #[test]
    fn le_journal_garde_les_500_dernieres() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        for n in 0..OPERATIONS_MAX + 3 {
            consigner(&dossier, "essai", &n.to_string());
        }
        let ops = lire(&dossier);
        assert_eq!(ops.len(), OPERATIONS_MAX);
        assert_eq!(ops[0].bilan, "3");
    }

    #[test]
    fn un_journal_illisible_repart_de_zero() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        fs::write(dossier.journal(), "{ abîmé").unwrap();
        assert!(lire(&dossier).is_empty());
        consigner(&dossier, "essai", "repart");
        assert_eq!(lire(&dossier).len(), 1);
        let cote = temp.path().join(ILLISIBLE);
        assert_eq!(fs::read_to_string(&cote).unwrap(), "{ abîmé");
    }

    #[test]
    fn le_journal_d_une_ancienne_version_est_garde_une_seule_fois() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let ancien = r#"{"format":"v2","lignes":[]}"#;
        fs::write(dossier.journal(), ancien).unwrap();
        consigner(&dossier, "essai", "premier");
        fs::write(dossier.journal(), "abîmé ensuite").unwrap();
        consigner(&dossier, "essai", "second");
        assert_eq!(fs::read_to_string(temp.path().join(ILLISIBLE)).unwrap(), ancien);
    }

    #[test]
    fn la_date_porte_son_decalage() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        consigner(&dossier, "essai", "date");
        let date = &lire(&dossier)[0].date;
        let rfc3339 = time::format_description::well_known::Rfc3339;
        assert!(OffsetDateTime::parse(date, &rfc3339).is_ok(), "{date}");
    }

    #[test]
    fn la_date_est_a_la_seconde_avec_un_decalage_chiffre() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let quand = time::macros::datetime!(2026-11-21 19:05:00.123 +1);
        consigner_a(&dossier, "essai", "heure locale", quand);
        consigner_a(&dossier, "essai", "UTC", quand.to_offset(time::UtcOffset::UTC));
        let ops = lire(&dossier);
        assert_eq!(ops[0].date, "2026-11-21T19:05:00+01:00");
        assert_eq!(ops[1].date, "2026-11-21T18:05:00+00:00");
    }

    #[test]
    fn un_dossier_impossible_ne_fait_pas_echouer() {
        let temp = tempfile::tempdir().unwrap();
        let fichier = temp.path().join("pas-un-dossier");
        fs::write(&fichier, "x").unwrap();
        consigner(&Dossier::a(fichier.join("dessous")), "essai", "rien");
    }
}
