//! La bascule du DNS de Windows vers le résolveur local. La configuration d'origine est écrite avant toute
//! modification, dans le dossier réservé : elle se rétablit carte par carte, même après un plantage.

pub mod surveillance;
pub mod windows;

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const BOUCLE_V4: &str = "127.0.0.1";
pub const BOUCLE_V6: &str = "::1";

/// Une carte réseau et son DNS. `statique_*` vide : DNS automatique.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Carte {
    pub guid: String,
    pub nom: String,
    pub statique_v4: Vec<String>,
    pub statique_v6: Vec<String>,
    /// Les serveurs en vigueur au moment de la lecture.
    pub serveurs: Vec<String>,
}

impl Carte {
    /// La carte n'interroge-t-elle que le résolveur local ?
    #[must_use]
    pub fn sur_la_boucle(&self, ipv6: bool) -> bool {
        !self.serveurs.is_empty()
            && self
                .serveurs
                .iter()
                .all(|s| s == BOUCLE_V4 || (ipv6 && s == BOUCLE_V6))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Photo {
    pub ipv6: bool,
    pub cartes: Vec<Carte>,
    /// `DisableSmartNameResolution` avant la bascule ; rien si la valeur n'existait pas.
    pub politique: Option<u32>,
}

/// Ce que la bascule demande à Windows.
pub trait Systeme {
    fn cartes(&self) -> Result<Vec<Carte>, String>;
    /// Pose les serveurs fixes d'une carte pour les deux familles ; une liste vide rend la famille automatique.
    fn poser_dns(&self, guid: &str, v4: &[String], v6: &[String]) -> Result<(), String>;
    fn politique(&self) -> Result<Option<u32>, String>;
    fn poser_politique(&self, valeur: Option<u32>) -> Result<(), String>;
    fn vider_cache(&self);
}

pub struct Bascule<S> {
    systeme: S,
    chemin: PathBuf,
    photo: Option<Photo>,
}

/// La boucle locale n'est jamais une configuration d'origine : la noter couperait Internet à la restauration.
fn sans_boucle(serveurs: &[String]) -> Vec<String> {
    serveurs
        .iter()
        .filter(|s| *s != BOUCLE_V4 && *s != BOUCLE_V6)
        .cloned()
        .collect()
}

impl<S: Systeme> Bascule<S> {
    pub fn new(systeme: S, chemin: PathBuf) -> Self {
        Self {
            systeme,
            chemin,
            photo: None,
        }
    }

    #[cfg(test)]
    fn active(&self) -> bool {
        self.photo.is_some()
    }

    /// Écrit la photo d'un seul geste : à côté, puis renommée.
    fn ecrire(&self, photo: &Photo) -> Result<(), String> {
        let echec = |e: std::io::Error| format!("photo du DNS non écrite : {e}");
        let texte = serde_json::to_vec_pretty(photo).map_err(|e| format!("photo du DNS non écrite : {e}"))?;
        let provisoire = self.chemin.with_extension("tmp");
        let mut fichier = fs::File::create(&provisoire).map_err(echec)?;
        std::io::Write::write_all(&mut fichier, &texte).map_err(echec)?;
        fichier.sync_all().map_err(echec)?;
        drop(fichier);
        fs::rename(&provisoire, &self.chemin).map_err(echec)
    }

    fn pointer(&self, carte: &Carte, ipv6: bool) -> Result<(), String> {
        let v6 = if ipv6 {
            vec![BOUCLE_V6.to_owned()]
        } else {
            Vec::new()
        };
        self.systeme.poser_dns(&carte.guid, &[BOUCLE_V4.to_owned()], &v6)
    }

    fn a_noter(mut carte: Carte) -> Carte {
        carte.statique_v4 = sans_boucle(&carte.statique_v4);
        carte.statique_v6 = sans_boucle(&carte.statique_v6);
        carte
    }

    /// Note la configuration d'origine, puis fait pointer chaque carte sur la boucle locale.
    ///
    /// # Errors
    /// Aucune carte, photo impossible, ou aucune carte basculée : la configuration d'origine est alors en place.
    pub fn activer(&mut self, ipv6: bool) -> Result<(), String> {
        if self.photo.is_some() {
            return Ok(());
        }
        // Une photo d'un arrêt brutal est la vraie origine : elle se rétablit avant d'en prendre une autre.
        self.reprendre_reste()?;
        let cartes = self.systeme.cartes()?;
        if cartes.is_empty() {
            return Err("aucune carte réseau active".to_owned());
        }
        let photo = Photo {
            ipv6,
            cartes: cartes.iter().cloned().map(Self::a_noter).collect(),
            politique: self.systeme.politique()?,
        };
        self.ecrire(&photo)?;
        self.photo = Some(photo);
        // Sans cela, Windows interroge aussi les DNS des autres cartes et peut contourner le résolveur.
        let politique = self.systeme.poser_politique(Some(1));
        let reussies = cartes.iter().filter(|c| self.pointer(c, ipv6).is_ok()).count();
        if reussies == 0 || politique.is_err() {
            self.restaurer()?;
            return Err("Windows n'a pas accepté la bascule du DNS : sa configuration est remise".to_owned());
        }
        self.systeme.vider_cache();
        Ok(())
    }

    /// Après un changement de cartes : les nouvelles sont notées puis basculées, celles revenues à un autre DNS sont
    /// rebasculées.
    pub fn realigner(&mut self) -> Result<(), String> {
        let Some(mut photo) = self.photo.clone() else {
            return Ok(());
        };
        let mut change = false;
        for carte in self.systeme.cartes()? {
            let connue = photo.cartes.iter().any(|c| c.guid == carte.guid);
            if !connue {
                photo.cartes.push(Self::a_noter(carte.clone()));
                self.ecrire(&photo)?;
                self.photo = Some(photo.clone());
            } else if carte.sur_la_boucle(photo.ipv6) {
                continue;
            }
            change |= self.pointer(&carte, photo.ipv6).is_ok();
        }
        if change {
            self.systeme.vider_cache();
        }
        Ok(())
    }

    /// Rend à chaque carte sa configuration d'origine. La photo ne disparaît que si tout est revenu.
    ///
    /// # Errors
    /// Une carte ou la stratégie n'a pas repris sa valeur : la photo reste, pour un nouvel essai.
    pub fn restaurer(&mut self) -> Result<(), String> {
        let Some(photo) = self.photo.take() else {
            return Ok(());
        };
        let presentes = self.systeme.cartes().unwrap_or_default();
        let mut manquees = Vec::new();
        for carte in &photo.cartes {
            let rendu = self
                .systeme
                .poser_dns(&carte.guid, &carte.statique_v4, &carte.statique_v6);
            // Une carte débranchée qui refuse n'est pas une panne : elle reviendra avec sa configuration d'avant,
            // et ne compte que si elle est là.
            if rendu.is_err() && presentes.iter().any(|p| p.guid == carte.guid) {
                manquees.push(carte.nom.clone());
            }
        }
        // Une écriture acceptée ne suffit pas : une carte encore sur la boucle n'aurait plus Internet. La photo ne
        // garde jamais la boucle comme origine, donc la voir ici dit que rien n'a été rendu.
        for carte in self.systeme.cartes().unwrap_or_default() {
            let sur_la_boucle = carte
                .statique_v4
                .iter()
                .chain(&carte.statique_v6)
                .any(|s| s == BOUCLE_V4 || s == BOUCLE_V6);
            let notee = photo.cartes.iter().any(|c| c.guid == carte.guid);
            if notee && sur_la_boucle && !manquees.contains(&carte.nom) {
                manquees.push(carte.nom);
            }
        }
        if self.systeme.poser_politique(photo.politique).is_err() {
            manquees.push("la stratégie DNS".to_owned());
        }
        self.systeme.vider_cache();
        if manquees.is_empty() {
            fs::remove_file(&self.chemin).map_err(|e| format!("photo du DNS non retirée : {e}"))?;
            return Ok(());
        }
        self.photo = Some(photo);
        Err(format!(
            "le DNS d'origine n'est pas revenu sur : {}",
            manquees.join(", ")
        ))
    }

    /// Rend la configuration notée par la 0.12, dont `chemin` est la photo. Une carte que l'utilisateur a réglée
    /// lui-même depuis n'est pas touchée.
    ///
    /// # Errors
    /// Les cartes ne se lisent pas, ou la restauration échoue : la photo reste.
    pub fn rendre(&mut self, mut photo: Photo) -> Result<(), String> {
        let presentes = self.systeme.cartes()?;
        photo.cartes.retain(|notee| {
            presentes.iter().find(|p| p.guid == notee.guid).is_none_or(|p| {
                p.statique_v4
                    .iter()
                    .chain(&p.statique_v6)
                    .any(|s| s == BOUCLE_V4 || s == BOUCLE_V6)
            })
        });
        self.photo = Some(photo);
        self.restaurer()
    }

    /// Au démarrage : une photo restée d'un arrêt brutal est rétablie. Rend vrai s'il y en avait une.
    ///
    /// # Errors
    /// La restauration échoue.
    pub fn reprendre_reste(&mut self) -> Result<bool, String> {
        if self.photo.is_some() {
            return Ok(false);
        }
        let Ok(texte) = fs::read(&self.chemin) else {
            return Ok(false);
        };
        match serde_json::from_slice::<Photo>(&texte) {
            Ok(photo) if !photo.cartes.is_empty() => {
                self.photo = Some(photo);
                self.restaurer()?;
                Ok(true)
            }
            _ => {
                let _ = fs::remove_file(&self.chemin);
                Ok(false)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[derive(Default)]
    struct Faux {
        cartes: RefCell<Vec<Carte>>,
        politique: RefCell<Option<u32>>,
        refuse: RefCell<Vec<String>>,
        /// Accepte une liste vide sans rien changer : la carte garde son DNS.
        sourd: RefCell<bool>,
    }

    impl Systeme for &Faux {
        fn cartes(&self) -> Result<Vec<Carte>, String> {
            Ok(self.cartes.borrow().clone())
        }
        fn poser_dns(&self, guid: &str, v4: &[String], v6: &[String]) -> Result<(), String> {
            if self.refuse.borrow().iter().any(|g| g == guid) {
                return Err("refus".to_owned());
            }
            if *self.sourd.borrow() && v4.is_empty() && v6.is_empty() {
                return Ok(());
            }
            let mut cartes = self.cartes.borrow_mut();
            let carte = cartes.iter_mut().find(|c| c.guid == guid).ok_or("absente")?;
            carte.statique_v4 = v4.to_vec();
            carte.statique_v6 = v6.to_vec();
            carte.serveurs = v4.iter().chain(v6).cloned().collect();
            if carte.serveurs.is_empty() {
                carte.serveurs = vec!["192.168.1.1".to_owned()];
            }
            Ok(())
        }
        fn politique(&self) -> Result<Option<u32>, String> {
            Ok(*self.politique.borrow())
        }
        fn poser_politique(&self, valeur: Option<u32>) -> Result<(), String> {
            *self.politique.borrow_mut() = valeur;
            Ok(())
        }
        fn vider_cache(&self) {}
    }

    fn carte(guid: &str, fixe: &[&str]) -> Carte {
        let fixe: Vec<String> = fixe.iter().map(|s| (*s).to_owned()).collect();
        Carte {
            guid: guid.to_owned(),
            nom: format!("Carte {guid}"),
            serveurs: if fixe.is_empty() {
                vec!["192.168.1.1".to_owned()]
            } else {
                fixe.clone()
            },
            statique_v4: fixe,
            statique_v6: Vec::new(),
        }
    }

    fn banc(cartes: Vec<Carte>) -> (Faux, tempfile::TempDir) {
        let faux = Faux {
            cartes: RefCell::new(cartes),
            ..Faux::default()
        };
        (faux, tempfile::tempdir().unwrap())
    }

    #[test]
    fn la_bascule_note_l_origine_puis_la_rend_a_chaque_carte() {
        let (faux, temp) = banc(vec![carte("a", &[]), carte("b", &["9.9.9.9"])]);
        let chemin = temp.path().join("dns-origine.json");
        let avant = faux.cartes.borrow().clone();
        let mut bascule = Bascule::new(&faux, chemin.clone());
        bascule.activer(true).unwrap();
        assert!(chemin.is_file());
        assert!(faux.cartes.borrow().iter().all(|c| c.sur_la_boucle(true)));
        assert_eq!(*faux.politique.borrow(), Some(1));

        bascule.restaurer().unwrap();
        assert_eq!(*faux.cartes.borrow(), avant);
        assert_eq!(*faux.politique.borrow(), None);
        assert!(!chemin.exists() && !bascule.active());
    }

    #[test]
    fn une_photo_restee_d_un_arret_brutal_se_retablit() {
        let (faux, temp) = banc(vec![carte("a", &["9.9.9.9"])]);
        let chemin = temp.path().join("dns-origine.json");
        Bascule::new(&faux, chemin.clone()).activer(false).unwrap();
        let mut neuve = Bascule::new(&faux, chemin.clone());
        assert!(neuve.reprendre_reste().unwrap());
        assert_eq!(faux.cartes.borrow()[0].statique_v4, ["9.9.9.9"]);
        assert!(!chemin.exists());
        assert!(!neuve.reprendre_reste().unwrap());
    }

    #[test]
    fn la_boucle_locale_n_est_jamais_notee_comme_origine() {
        let (faux, temp) = banc(vec![carte("a", &["127.0.0.1"])]);
        let mut bascule = Bascule::new(&faux, temp.path().join("p.json"));
        bascule.activer(false).unwrap();
        bascule.restaurer().unwrap();
        assert!(faux.cartes.borrow()[0].statique_v4.is_empty());
    }

    #[test]
    fn une_nouvelle_carte_ou_un_dns_change_est_rebascule() {
        let (faux, temp) = banc(vec![carte("a", &[])]);
        let mut bascule = Bascule::new(&faux, temp.path().join("p.json"));
        bascule.activer(false).unwrap();
        faux.cartes.borrow_mut()[0].serveurs = vec!["192.168.1.1".to_owned()];
        faux.cartes.borrow_mut().push(carte("b", &["8.8.8.8"]));
        bascule.realigner().unwrap();
        assert!(faux.cartes.borrow().iter().all(|c| c.sur_la_boucle(false)));
        bascule.restaurer().unwrap();
        assert_eq!(faux.cartes.borrow()[1].statique_v4, ["8.8.8.8"]);
    }

    #[test]
    fn une_carte_qui_refuse_garde_la_photo_et_se_dit() {
        let (faux, temp) = banc(vec![carte("a", &["9.9.9.9"]), carte("b", &[])]);
        let chemin = temp.path().join("p.json");
        let mut bascule = Bascule::new(&faux, chemin.clone());
        bascule.activer(false).unwrap();
        faux.refuse.borrow_mut().push("a".to_owned());
        assert!(bascule.restaurer().unwrap_err().contains("Carte a"));
        assert!(chemin.is_file() && bascule.active());
        faux.refuse.borrow_mut().clear();
        bascule.restaurer().unwrap();
        assert!(!chemin.exists());
    }

    #[test]
    fn une_carte_restee_sur_la_boucle_n_est_pas_dite_rendue() {
        let (faux, temp) = banc(vec![carte("a", &[])]);
        let chemin = temp.path().join("p.json");
        let mut bascule = Bascule::new(&faux, chemin.clone());
        bascule.activer(false).unwrap();
        *faux.sourd.borrow_mut() = true;
        assert!(bascule.restaurer().unwrap_err().contains("Carte a"));
        assert!(chemin.is_file() && bascule.active());
    }

    #[test]
    fn la_photo_de_la_0_12_rend_les_cartes_restees_sur_la_boucle_seulement() {
        let (faux, temp) = banc(vec![carte("a", &["127.0.0.1"]), carte("b", &["8.8.8.8"])]);
        *faux.politique.borrow_mut() = Some(1);
        let chemin = temp.path().join("dns-backup.json");
        fs::write(&chemin, b"{}").unwrap();
        let photo = Photo {
            ipv6: false,
            // « c » n'est plus branchée : elle ne doit pas faire échouer le reste.
            cartes: vec![
                carte("a", &["9.9.9.9"]),
                carte("b", &["1.1.1.1"]),
                carte("c", &[]),
            ],
            politique: None,
        };
        Bascule::new(&faux, chemin.clone()).rendre(photo).unwrap();
        assert_eq!(faux.cartes.borrow()[0].statique_v4, ["9.9.9.9"]);
        assert_eq!(faux.cartes.borrow()[1].statique_v4, ["8.8.8.8"]);
        assert_eq!(*faux.politique.borrow(), None);
        assert!(!chemin.exists());
    }

    #[test]
    fn si_aucune_carte_ne_bascule_rien_ne_reste_change() {
        let (faux, temp) = banc(vec![carte("a", &[])]);
        faux.refuse.borrow_mut().push("a".to_owned());
        let mut bascule = Bascule::new(&faux, temp.path().join("p.json"));
        assert!(bascule.activer(false).is_err());
        assert_eq!(*faux.politique.borrow(), None);
    }
}
