//! Module « Raccourcis clavier globaux » (docs/CONTRAT.md, « Modules en option ») : ce qui ne demande pas la fenêtre.
//!
//! Un raccourci s'écrit comme l'utilisateur le lit : `Ctrl+Alt+K`, `Ctrl+Maj+F5`, `Win+Alt+Espace`. Il demande au
//! moins Ctrl, Alt ou Win : un raccourci global sans eux prendrait une touche de frappe à toutes les applis.
//!
//! L'enregistrement auprès de Windows et les réglages sont dans `fenetre::raccourcis`.

use std::fmt;

/// Un raccourci que l'appli propose, déclaré par `Appli::raccourcis`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RaccourciDeclare {
    /// Le nom stable du raccourci, pour l'appli et pour `reglages.json` : minuscules, chiffres, tirets.
    pub id: &'static str,
    /// Ce qu'il fait, tel que les Paramètres l'affichent (« Capturer l'écran »).
    pub description: &'static str,
    /// La combinaison proposée ; `None` : désactivé tant que l'utilisateur n'en choisit pas une.
    pub par_defaut: Option<&'static str>,
}

/// Un identifiant acceptable : 1 à 32 minuscules, chiffres ou tirets.
pub fn id_valide(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// Les modificateurs, aux valeurs de `RegisterHotKey`.
pub const ALT: u32 = 0x1;
pub const CTRL: u32 = 0x2;
pub const MAJ: u32 = 0x4;
pub const WIN: u32 = 0x8;

/// Une combinaison lue : modificateurs et code de touche virtuelle de Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Combinaison {
    pub modificateurs: u32,
    pub touche: u32,
}

/// Les touches acceptées, hors lettres, chiffres et F1 à F24 : nom affiché et code de Windows.
const TOUCHES: &[(&str, u32)] = &[
    ("Espace", 0x20),
    ("PagePréc", 0x21),
    ("PageSuiv", 0x22),
    ("Fin", 0x23),
    ("Début", 0x24),
    ("Gauche", 0x25),
    ("Haut", 0x26),
    ("Droite", 0x27),
    ("Bas", 0x28),
    ("Inser", 0x2D),
    ("Suppr", 0x2E),
];

fn touche_depuis(nom: &str) -> Option<u32> {
    let majuscule = nom.to_uppercase();
    let mut lettres = majuscule.chars();
    if let (Some(c), None) = (lettres.next(), lettres.next())
        && (c.is_ascii_uppercase() || c.is_ascii_digit())
    {
        return Some(u32::from(c));
    }
    if let Some(n) = majuscule.strip_prefix('F').and_then(|n| n.parse::<u32>().ok())
        && (1..=24).contains(&n)
    {
        return Some(0x70 + n - 1);
    }
    TOUCHES
        .iter()
        .find(|(t, _)| t.eq_ignore_ascii_case(nom) || t.to_lowercase() == nom.to_lowercase())
        .map(|(_, code)| *code)
}

fn nom_de_touche(code: u32) -> Option<String> {
    match code {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(code).map(String::from),
        0x70..=0x87 => Some(format!("F{}", code - 0x70 + 1)),
        _ => TOUCHES
            .iter()
            .find(|(_, c)| *c == code)
            .map(|(t, _)| (*t).to_owned()),
    }
}

/// Pourquoi une combinaison est refusée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refus {
    Vide,
    ModificateurInconnu(String),
    ToucheInconnue(String),
    SansTouche,
    SansCtrlAltWin,
}

impl fmt::Display for Refus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Vide => write!(f, "combinaison vide"),
            Self::ModificateurInconnu(m) => write!(f, "« {m} » n'est pas Ctrl, Alt, Maj ou Win"),
            Self::ToucheInconnue(t) => write!(f, "touche « {t} » non prise en charge"),
            Self::SansTouche => write!(f, "il manque la touche, après les modificateurs"),
            Self::SansCtrlAltWin => write!(f, "un raccourci global demande Ctrl, Alt ou Win"),
        }
    }
}

impl Combinaison {
    /// Lit `Ctrl+Alt+K` (casse et espaces libres ; `Shift` et `Control` acceptés).
    ///
    /// # Errors
    /// La raison du refus, à montrer telle quelle.
    pub fn lire(texte: &str) -> Result<Self, Refus> {
        let morceaux: Vec<&str> = texte.split('+').map(str::trim).collect();
        if texte.trim().is_empty() {
            return Err(Refus::Vide);
        }
        let (touche, modificateurs) = morceaux.split_last().ok_or(Refus::Vide)?;
        let mut masque = 0;
        for m in modificateurs {
            masque |= match m.to_lowercase().as_str() {
                "ctrl" | "control" => CTRL,
                "alt" => ALT,
                "maj" | "shift" => MAJ,
                "win" => WIN,
                _ => return Err(Refus::ModificateurInconnu((*m).to_owned())),
            };
        }
        if touche.is_empty() {
            return Err(Refus::SansTouche);
        }
        let code = touche_depuis(touche).ok_or_else(|| Refus::ToucheInconnue((*touche).to_owned()))?;
        if masque & (CTRL | ALT | WIN) == 0 {
            return Err(Refus::SansCtrlAltWin);
        }
        Ok(Self {
            modificateurs: masque,
            touche: code,
        })
    }
}

/// L'écriture normale : `Ctrl+Alt+Maj+Win+Touche`, toujours dans cet ordre.
impl fmt::Display for Combinaison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (masque, nom) in [(CTRL, "Ctrl"), (ALT, "Alt"), (MAJ, "Maj"), (WIN, "Win")] {
            if self.modificateurs & masque != 0 {
                write!(f, "{nom}+")?;
            }
        }
        write!(
            f,
            "{}",
            nom_de_touche(self.touche).unwrap_or_else(|| "?".to_owned())
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lecture_et_ecriture_normale() {
        for (entree, sortie) in [
            ("Ctrl+Alt+K", "Ctrl+Alt+K"),
            ("alt + ctrl + k", "Ctrl+Alt+K"),
            ("Shift+Control+F5", "Ctrl+Maj+F5"),
            ("Win+Alt+espace", "Alt+Win+Espace"),
            ("Ctrl+Début", "Ctrl+Début"),
            ("Ctrl+7", "Ctrl+7"),
            ("Ctrl+F24", "Ctrl+F24"),
        ] {
            assert_eq!(Combinaison::lire(entree).unwrap().to_string(), sortie, "{entree}");
        }
    }

    #[test]
    fn codes_de_windows() {
        let c = Combinaison::lire("Ctrl+Maj+F5").unwrap();
        assert_eq!((c.modificateurs, c.touche), (CTRL | MAJ, 0x74));
        assert_eq!(Combinaison::lire("Alt+A").unwrap().touche, 0x41);
    }

    #[test]
    fn refus() {
        assert_eq!(Combinaison::lire(""), Err(Refus::Vide));
        assert_eq!(Combinaison::lire("K"), Err(Refus::SansCtrlAltWin));
        assert_eq!(Combinaison::lire("Maj+K"), Err(Refus::SansCtrlAltWin));
        assert_eq!(Combinaison::lire("Ctrl+"), Err(Refus::SansTouche));
        assert_eq!(
            Combinaison::lire("Hyper+K"),
            Err(Refus::ModificateurInconnu("Hyper".into()))
        );
        assert_eq!(
            Combinaison::lire("Ctrl+F25"),
            Err(Refus::ToucheInconnue("F25".into()))
        );
        assert_eq!(
            Combinaison::lire("Ctrl+é"),
            Err(Refus::ToucheInconnue("é".into()))
        );
    }

    #[test]
    fn identifiants() {
        assert!(id_valide("capturer-ecran"));
        assert!(!id_valide("Capturer"));
        assert!(!id_valide(""));
        assert!(!id_valide("a b"));
    }
}
