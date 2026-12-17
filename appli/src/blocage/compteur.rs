//! Les requêtes bloquées, comptées dans le journal d'Unbound, lu par morceaux depuis la dernière lecture.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::{TEMOIN, domaine};

const REPERE: &str = " always_null ";
const LECTURE_MAX: u64 = 4 * 1024 * 1024;
const DOMAINES_SUIVIS: usize = 5_000;
/// Au-delà, le journal est reparti de zéro en relançant Unbound.
pub const JOURNAL_MAX: u64 = 20 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bloque {
    pub nom: String,
    pub fois: u64,
}

/// Le domaine d'une ligne de blocage, ou rien.
fn ligne(texte: &str) -> Option<String> {
    let tete = texte.get(..texte.find(REPERE)?)?.trim_end();
    let nom = domaine(tete.rsplit(' ').next()?)?;
    (nom != TEMOIN).then_some(nom)
}

pub struct Compteur {
    chemin: PathBuf,
    lus: u64,
    pub total: u64,
    domaines: HashMap<String, u64>,
}

impl Compteur {
    #[must_use]
    pub fn new(chemin: &Path) -> Self {
        Self {
            chemin: chemin.to_path_buf(),
            lus: 0,
            total: 0,
            domaines: HashMap::new(),
        }
    }

    /// Lit ce qui s'est ajouté. Rend la taille du journal.
    pub fn relever(&mut self) -> u64 {
        let Ok(mut fichier) = File::open(&self.chemin) else {
            self.lus = 0;
            return 0;
        };
        let taille = fichier.metadata().map_or(0, |m| m.len());
        if taille < self.lus {
            self.lus = 0;
        }
        if taille == self.lus || fichier.seek(SeekFrom::Start(self.lus)).is_err() {
            return taille;
        }
        let mut morceau = Vec::new();
        if fichier.take(LECTURE_MAX).read_to_end(&mut morceau).is_err() {
            return taille;
        }
        let Some(fin) = morceau.iter().rposition(|o| *o == b'\n') else {
            if morceau.len() as u64 == LECTURE_MAX {
                self.lus += LECTURE_MAX;
            }
            return taille;
        };
        self.lus += fin as u64 + 1;
        let complet = String::from_utf8_lossy(morceau.get(..fin).unwrap_or_default()).into_owned();
        for nom in complet.lines().filter_map(ligne) {
            self.total += 1;
            if self.domaines.contains_key(&nom) || self.domaines.len() < DOMAINES_SUIVIS {
                *self.domaines.entry(nom).or_default() += 1;
            }
        }
        taille
    }

    /// Les `n` domaines les plus bloqués.
    #[must_use]
    pub fn classement(&self, n: usize) -> Vec<Bloque> {
        let mut tous: Vec<Bloque> = self
            .domaines
            .iter()
            .map(|(nom, fois)| Bloque {
                nom: nom.clone(),
                fois: *fois,
            })
            .collect();
        tous.sort_by(|a, b| b.fois.cmp(&a.fois).then_with(|| a.nom.cmp(&b.nom)));
        tous.truncate(n);
        tous
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    const LIGNE: &str =
        "[1700000000] unbound[1:0] info: pub.exemple.net. always_null 127.0.0.1@5 pub.exemple.net. A IN\n";

    #[test]
    fn les_blocages_sont_comptes_une_seule_fois_et_classes() {
        let temp = tempfile::tempdir().unwrap();
        let journal = temp.path().join("unbound.log");
        let mut compteur = Compteur::new(&journal);
        assert_eq!(compteur.relever(), 0);
        let autre = LIGNE.replace("pub.", "suivi.");
        let temoin = LIGNE.replace("pub.exemple.net", TEMOIN);
        std::fs::write(
            &journal,
            format!("{LIGNE}{autre}{LIGNE}{temoin}bruit\n{}", &LIGNE[..20]),
        )
        .unwrap();
        compteur.relever();
        compteur.relever();
        assert_eq!(compteur.total, 3);
        let classement = compteur.classement(1);
        assert_eq!(classement.len(), 1);
        assert_eq!(
            (classement[0].nom.as_str(), classement[0].fois),
            ("pub.exemple.net", 2)
        );

        // La ligne coupée se termine : elle compte une fois.
        let mut suite = std::fs::OpenOptions::new().append(true).open(&journal).unwrap();
        suite.write_all(&LIGNE.as_bytes()[20..]).unwrap();
        compteur.relever();
        assert_eq!(compteur.total, 4);

        // Un journal reparti de zéro se relit depuis le début.
        std::fs::write(&journal, LIGNE).unwrap();
        compteur.relever();
        assert_eq!(compteur.total, 5);
    }
}
