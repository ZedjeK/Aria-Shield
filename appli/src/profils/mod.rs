//! Les profils VPN : le carnet (nom, serveur, clé publique, adresses, entretien) sous `appli.vpn` de `reglages.json`,
//! et les clés dans le coffre du socle (`secrets\vpn-<id>-cle` et `vpn-<id>-psk`). Aucune clé ne revient vers
//! l'interface ni ne va au journal. Ce module ne touche pas au réseau : le tunnel est dans `tunnel`.

pub mod conf;
pub mod saisie;

use aria_coeur::secrets::{Coffre, Protection};
use aria_coeur::{Dossier, Reglages};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::protection::demande::Demande;
use saisie::{Erreurs, NOM_MAX, Saisie};

/// Le nombre de profils au plus.
pub const PROFILS_MAX: usize = 20;
/// La clé du carnet dans les réglages de l'appli. Ce module n'écrit qu'elle.
const RUBRIQUE: &str = "vpn";

/// Ce qu'un profil a de lisible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profil {
    pub id: String,
    pub nom: String,
    pub serveur: String,
    pub cle_publique: String,
    pub adresses: Vec<String>,
    pub entretien: u16,
    /// Le profil a une clé partagée, au coffre.
    pub cle_partagee: bool,
}

/// Un profil tel que l'interface le montre : jamais de clé.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Vue {
    #[serde(flatten)]
    pub profil: Profil,
    /// Celui que la protection utilisera.
    pub actif: bool,
    /// Ses clés se relisent ; sinon elles sont à ressaisir.
    pub complet: bool,
    /// Il a une adresse IPv6 dans le tunnel.
    pub ipv6: bool,
}

#[derive(Debug, Default, Serialize)]
struct Carnet {
    actif: String,
    profils: Vec<Profil>,
}

/// Douze chiffres hexadécimaux : le seul identifiant qui devient un nom de fichier.
fn id_valide(id: &str) -> bool {
    id.len() == 12
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn nouvel_id() -> Result<String, String> {
    let mut octets = [0_u8; 6];
    getrandom::fill(&mut octets).map_err(|e| format!("Windows n'a pas tiré d'identifiant : {e}"))?;
    Ok(octets.iter().map(|o| format!("{o:02x}")).collect())
}

/// Un profil du fichier, champ par champ ; rien si son identifiant n'en est pas un.
fn profil(valeur: &Value) -> Option<Profil> {
    let objet = valeur.as_object()?;
    let texte = |cle: &str| {
        objet
            .get(cle)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let id = texte("id");
    if !id_valide(&id) {
        return None;
    }
    Some(Profil {
        id,
        nom: texte("nom"),
        serveur: texte("serveur"),
        cle_publique: texte("clePublique"),
        adresses: objet
            .get("adresses")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default(),
        entretien: objet
            .get("entretien")
            .and_then(Value::as_u64)
            .and_then(|n| u16::try_from(n).ok())
            .unwrap_or_default(),
        cle_partagee: objet.get("clePartagee").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn nom_de_cle(id: &str) -> String {
    format!("vpn-{id}-cle")
}

fn nom_de_partagee(id: &str) -> String {
    format!("vpn-{id}-psk")
}

/// Met au coffre les clés données, et retire celles qui ne le sont pas.
fn poser_cles<P: Protection>(
    coffre: &Coffre<'_, P>,
    id: &str,
    privee: Option<&str>,
    partagee: Option<&str>,
) -> Result<(), String> {
    for (nom, cle) in [(nom_de_cle(id), privee), (nom_de_partagee(id), partagee)] {
        match cle {
            Some(cle) => coffre.enregistrer(&nom, cle),
            None => coffre.supprimer(&nom),
        }
        .map_err(|e| format!("clés non enregistrées : {e}"))?;
    }
    Ok(())
}

fn lire_cle<P: Protection>(coffre: &Coffre<'_, P>, nom: &str) -> Option<String> {
    coffre.lire(nom).ok().flatten()
}

impl Carnet {
    fn lire(dossier: &Dossier) -> Self {
        let appli: Map<String, Value> = Reglages::charger(dossier).de_l_appli();
        let Some(vpn) = appli.get(RUBRIQUE) else {
            return Self::default();
        };
        Self {
            actif: vpn
                .get("actif")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            profils: vpn
                .get("profils")
                .and_then(Value::as_array)
                .map(|p| p.iter().filter_map(profil).collect())
                .unwrap_or_default(),
        }
    }

    fn ecrire(&self, dossier: &Dossier) -> Result<(), String> {
        let echec = |e: String| format!("profils non enregistrés : {e}");
        let mut reglages = Reglages::charger(dossier);
        let mut appli: Map<String, Value> = reglages.de_l_appli();
        let carnet = serde_json::to_value(self).map_err(|e| echec(e.to_string()))?;
        appli.insert(RUBRIQUE.to_owned(), carnet);
        reglages.regler_l_appli(&appli).map_err(echec)?;
        reglages.enregistrer(dossier).map_err(|e| echec(e.to_string()))
    }

    fn rang(&self, id: &str) -> Result<usize, String> {
        self.profils
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| "profil introuvable".to_owned())
    }

    /// Le nom demandé, suivi de « (2) », « (3) »… s'il est déjà pris par un autre profil.
    fn nom_libre(&self, nom: &str, id: &str) -> String {
        let pris = |essai: &str| {
            self.profils
                .iter()
                .any(|p| p.id != id && p.nom.to_lowercase() == essai.to_lowercase())
        };
        if !pris(nom) {
            return nom.to_owned();
        }
        (2..=PROFILS_MAX + 2)
            .map(|n| {
                let suite = format!(" ({n})");
                let tete: String = nom.chars().take(NOM_MAX - suite.len()).collect();
                format!("{}{suite}", tete.trim_end())
            })
            .find(|essai| !pris(essai))
            .unwrap_or_else(|| nom.to_owned())
    }
}

/// Les profils, pour l'interface.
pub fn lister<P: Protection>(dossier: &Dossier, coffre: &Coffre<'_, P>) -> Vec<Vue> {
    let carnet = Carnet::lire(dossier);
    carnet
        .profils
        .into_iter()
        .map(|profil| Vue {
            actif: profil.id == carnet.actif,
            complet: lire_cle(coffre, &nom_de_cle(&profil.id)).is_some()
                && (!profil.cle_partagee || lire_cle(coffre, &nom_de_partagee(&profil.id)).is_some()),
            ipv6: profil.adresses.iter().any(|a| a.contains(':')),
            profil,
        })
        .collect()
}

/// Ajoute un profil (`id` absent) ou remplace celui de cet identifiant. Le premier profil devient l'actif. Rend les
/// champs refusés, vides quand tout est enregistré.
///
/// # Errors
/// Un profil introuvable, le carnet plein, ou une écriture qui échoue : rien n'a alors changé.
pub fn enregistrer<P: Protection>(
    dossier: &Dossier,
    coffre: &Coffre<'_, P>,
    id: Option<&str>,
    saisie: &Saisie,
) -> Result<Erreurs, String> {
    let mut carnet = Carnet::lire(dossier);
    let rang = id.map(|id| carnet.rang(id)).transpose()?;
    if rang.is_none() && carnet.profils.len() >= PROFILS_MAX {
        return Err(format!(
            "{PROFILS_MAX} profils au maximum : supprimes-en un d'abord"
        ));
    }
    let ancien = rang.and_then(|r| carnet.profils.get(r));
    let ancienne_privee = ancien.and_then(|p| lire_cle(coffre, &nom_de_cle(&p.id)));
    let ancienne_partagee = ancien
        .filter(|p| p.cle_partagee)
        .and_then(|p| lire_cle(coffre, &nom_de_partagee(&p.id)));
    // Une clé partagée perdue ne s'efface pas en silence : le profil ne se connecterait plus.
    let perdue = ancien.is_some_and(|p| p.cle_partagee)
        && ancienne_partagee.is_none()
        && saisie.cle_partagee.trim().is_empty();

    let valide = match saisie.valider(ancienne_privee.as_deref(), ancienne_partagee.as_deref()) {
        Ok(valide) if !perdue => valide,
        resultat => {
            let mut erreurs = resultat.err().unwrap_or_default();
            if perdue {
                erreurs.insert("clePartagee", "elle ne se relit plus : ressaisis-la".to_owned());
            }
            return Ok(erreurs);
        }
    };

    let id = match ancien {
        Some(p) => p.id.clone(),
        None => nouvel_id()?,
    };
    let profil = Profil {
        nom: carnet.nom_libre(&valide.nom, &id),
        id: id.clone(),
        serveur: valide.serveur,
        cle_publique: valide.cle_publique,
        adresses: valide.adresses,
        entretien: valide.entretien,
        cle_partagee: valide.cle_partagee.is_some(),
    };
    match rang.and_then(|r| carnet.profils.get_mut(r)) {
        Some(place) => *place = profil,
        None => carnet.profils.push(profil),
    }
    if carnet.rang(&carnet.actif).is_err() {
        carnet.actif.clone_from(&id);
    }

    let ecrit = poser_cles(
        coffre,
        &id,
        Some(&valide.cle_privee),
        valide.cle_partagee.as_deref(),
    )
    .and_then(|()| carnet.ecrire(dossier));
    if let Err(erreur) = ecrit {
        // Les clés d'avant reviennent ; un profil neuf n'en laisse aucune.
        let _ = poser_cles(
            coffre,
            &id,
            ancienne_privee.as_deref(),
            ancienne_partagee.as_deref(),
        );
        return Err(erreur);
    }
    Ok(Erreurs::new())
}

/// Ajoute le profil d'un fichier `.conf` et rend son nom et les notes à montrer.
///
/// # Errors
/// Le texte n'est pas une configuration acceptable, ou le profil ne s'enregistre pas.
pub fn importer<P: Protection>(
    dossier: &Dossier,
    coffre: &Coffre<'_, P>,
    nom: &str,
    texte: &str,
) -> Result<Vec<String>, String> {
    let (saisie, notes) = conf::lire(texte, nom)?;
    let erreurs = enregistrer(dossier, coffre, None, &saisie)?;
    if erreurs.is_empty() {
        return Ok(notes);
    }
    let detail: Vec<String> = erreurs
        .iter()
        .map(|(champ, message)| format!("{} : {message}", ligne_du_fichier(champ)))
        .collect();
    Err(format!("valeurs incorrectes. {}", detail.join(" ; ")))
}

/// Le nom qu'un champ porte dans un fichier `.conf`.
fn ligne_du_fichier(champ: &str) -> &str {
    match champ {
        "nom" => "nom du fichier",
        "clePrivee" => "PrivateKey",
        "clePartagee" => "PresharedKey",
        "clePublique" => "PublicKey",
        "adresses" => "Address",
        "serveur" => "Endpoint",
        "entretien" => "PersistentKeepalive",
        autre => autre,
    }
}

/// Retire un profil et ses clés. S'il était l'actif, le premier restant prend sa place.
///
/// # Errors
/// Un profil introuvable, ou une écriture qui échoue.
pub fn supprimer<P: Protection>(dossier: &Dossier, coffre: &Coffre<'_, P>, id: &str) -> Result<(), String> {
    let mut carnet = Carnet::lire(dossier);
    let rang = carnet.rang(id)?;
    let retire = carnet.profils.remove(rang);
    if carnet.actif == retire.id {
        carnet.actif = carnet.profils.first().map(|p| p.id.clone()).unwrap_or_default();
    }
    carnet.ecrire(dossier)?;
    poser_cles(coffre, &retire.id, None, None)
        .map_err(|_| "profil retiré, mais ses clés chiffrées restent dans secrets\\".to_owned())
}

/// Choisit le profil que la protection utilisera.
///
/// # Errors
/// Un profil introuvable, ou une écriture qui échoue.
pub fn choisir(dossier: &Dossier, id: &str) -> Result<(), String> {
    let mut carnet = Carnet::lire(dossier);
    carnet.rang(id)?;
    id.clone_into(&mut carnet.actif);
    carnet.ecrire(dossier)
}

/// Le profil `id`, ou l'actif, avec ses clés : ce que le processus élevé reçoit.
///
/// # Errors
/// Aucun profil, ou des clés qui ne se relisent plus.
pub fn pour_le_tunnel<P: Protection>(
    dossier: &Dossier,
    coffre: &Coffre<'_, P>,
    id: Option<&str>,
) -> Result<Demande, String> {
    let carnet = Carnet::lire(dossier);
    let id = id.unwrap_or(&carnet.actif);
    let profil = carnet
        .profils
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "aucun profil choisi : ajoute-en un dans VPN".to_owned())?;
    let relire = |nom: String| {
        lire_cle(coffre, &nom)
            .ok_or_else(|| "les clés de ce profil ne se relisent plus : ressaisis-les dans VPN".to_owned())
    };
    Ok(Demande {
        cle_privee: relire(nom_de_cle(&profil.id))?,
        cle_partagee: profil
            .cle_partagee
            .then(|| relire(nom_de_partagee(&profil.id)))
            .transpose()?,
        cle_publique: profil.cle_publique.clone(),
        serveur: profil.serveur.clone(),
        adresses: profil.adresses.clone(),
        entretien: profil.entretien,
    })
}

#[cfg(test)]
mod essais {
    use std::io;

    use super::saisie::essais::{cle, saisie};
    use super::*;

    /// Une imitation réversible de DPAPI.
    struct Imitation;

    impl Protection for Imitation {
        fn proteger(&self, clair: &[u8]) -> io::Result<Vec<u8>> {
            Ok(clair.iter().map(|o| o ^ 0x5a).collect())
        }
        fn deproteger(&self, chiffre: &[u8]) -> io::Result<Vec<u8>> {
            self.proteger(chiffre)
        }
    }

    struct Banc {
        _temp: tempfile::TempDir,
        dossier: Dossier,
    }

    impl Banc {
        fn neuf() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let dossier = Dossier::a(temp.path());
            Self { _temp: temp, dossier }
        }

        fn coffre(&self) -> Coffre<'static, Imitation> {
            Coffre::du_dossier(&self.dossier, &Imitation)
        }

        fn ajouter(&self, saisie: &Saisie) {
            assert!(
                enregistrer(&self.dossier, &self.coffre(), None, saisie)
                    .unwrap()
                    .is_empty()
            );
        }

        fn profils(&self) -> Vec<Vue> {
            lister(&self.dossier, &self.coffre())
        }

        fn reglages(&self) -> String {
            std::fs::read_to_string(self.dossier.reglages()).unwrap()
        }

        fn secrets(&self) -> usize {
            std::fs::read_dir(self.dossier.secrets()).map_or(0, Iterator::count)
        }
    }

    fn avec_partagee() -> Saisie {
        Saisie {
            cle_partagee: cle(3),
            ..saisie()
        }
    }

    #[test]
    fn le_tunnel_recoit_le_profil_actif_et_ses_cles() {
        let banc = Banc::neuf();
        assert!(pour_le_tunnel(&banc.dossier, &banc.coffre(), None).is_err());
        banc.ajouter(&avec_partagee());
        let demande = pour_le_tunnel(&banc.dossier, &banc.coffre(), None).unwrap();
        assert_eq!(demande.cle_privee, cle(1));
        assert_eq!(demande.cle_partagee, Some(cle(3)));
        assert!(demande.adresses.iter().all(|a| a.contains('/')));
    }

    #[test]
    fn les_cles_vont_au_coffre_et_nulle_part_ailleurs() {
        let banc = Banc::neuf();
        banc.ajouter(&avec_partagee());

        let profils = banc.profils();
        assert_eq!(profils.len(), 1);
        assert!(profils[0].actif && profils[0].complet && profils[0].ipv6);
        let montre = serde_json::to_string(&profils).unwrap();
        for secret in [cle(1), cle(3)] {
            assert!(!banc.reglages().contains(&secret));
            assert!(!montre.contains(&secret));
        }
        assert!(banc.reglages().contains(&cle(2)));
        assert_eq!(banc.secrets(), 2);
    }

    #[test]
    fn un_champ_refuse_n_ecrit_rien() {
        let banc = Banc::neuf();
        let faux = Saisie {
            serveur: "sans-port".to_owned(),
            ..saisie()
        };
        let erreurs = enregistrer(&banc.dossier, &banc.coffre(), None, &faux).unwrap();
        assert!(erreurs.contains_key("serveur"));
        assert!(!banc.dossier.reglages().exists());
        assert_eq!(banc.secrets(), 0);
    }

    #[test]
    fn modifier_sans_retaper_les_cles_les_garde() {
        let banc = Banc::neuf();
        banc.ajouter(&avec_partagee());
        let id = banc.profils()[0].profil.id.clone();
        let modifie = Saisie {
            cle_privee: String::new(),
            serveur: "203.0.113.20:51820".to_owned(),
            ..saisie()
        };

        assert!(
            enregistrer(&banc.dossier, &banc.coffre(), Some(&id), &modifie)
                .unwrap()
                .is_empty()
        );

        let apres = banc.profils();
        assert_eq!(apres[0].profil.serveur, "203.0.113.20:51820");
        assert!(apres[0].complet && apres[0].profil.cle_partagee);
        assert_eq!(apres[0].profil.nom, "Exemple Pays-Bas");
    }

    #[test]
    fn une_cle_illisible_se_redemande() {
        let banc = Banc::neuf();
        banc.ajouter(&avec_partagee());
        let id = banc.profils()[0].profil.id.clone();
        std::fs::remove_file(banc.dossier.secrets().join(format!("vpn-{id}-psk.dpapi"))).unwrap();

        assert!(!banc.profils()[0].complet);
        let erreurs = enregistrer(&banc.dossier, &banc.coffre(), Some(&id), &saisie()).unwrap();
        assert!(erreurs.contains_key("clePartagee"));
    }

    #[test]
    fn un_nom_deja_pris_est_numerote_sans_depasser_la_limite() {
        let banc = Banc::neuf();
        let long = Saisie {
            nom: "a".repeat(NOM_MAX),
            ..saisie()
        };
        banc.ajouter(&long);
        banc.ajouter(&long);
        let noms: Vec<String> = banc.profils().into_iter().map(|p| p.profil.nom).collect();
        assert_eq!(noms[1].chars().count(), NOM_MAX);
        assert!(noms[1].ends_with(" (2)"), "{}", noms[1]);
    }

    #[test]
    fn choisir_puis_supprimer_l_actif() {
        let banc = Banc::neuf();
        banc.ajouter(&avec_partagee());
        banc.ajouter(&saisie());
        let ids: Vec<String> = banc.profils().into_iter().map(|p| p.profil.id).collect();
        choisir(&banc.dossier, &ids[1]).unwrap();
        assert!(banc.profils()[1].actif);

        supprimer(&banc.dossier, &banc.coffre(), &ids[1]).unwrap();

        let reste = banc.profils();
        assert_eq!(reste.len(), 1);
        assert!(reste[0].actif);
        assert_eq!(banc.secrets(), 2);
        assert!(choisir(&banc.dossier, &ids[1]).is_err());
        assert!(supprimer(&banc.dossier, &banc.coffre(), "../autre").is_err());
    }

    #[test]
    fn le_vingt_et_unieme_profil_est_refuse() {
        let banc = Banc::neuf();
        for _ in 0..PROFILS_MAX {
            banc.ajouter(&saisie());
        }
        let erreur = enregistrer(&banc.dossier, &banc.coffre(), None, &saisie()).unwrap_err();
        assert!(erreur.contains("20 profils"), "{erreur}");
        assert_eq!(banc.secrets(), PROFILS_MAX);
    }

    #[test]
    fn les_autres_reglages_de_l_appli_restent() {
        let banc = Banc::neuf();
        let mut reglages = Reglages::default();
        let autres: Map<String, Value> =
            serde_json::from_str(r#"{"derniere": "discret", "exceptions": ["exemple.fr"]}"#).unwrap();
        reglages.regler_l_appli(&autres).unwrap();
        reglages.enregistrer(&banc.dossier).unwrap();

        banc.ajouter(&saisie());

        let relu: Map<String, Value> = Reglages::charger(&banc.dossier).de_l_appli();
        assert_eq!(relu["derniere"], "discret");
        assert_eq!(relu["exceptions"][0], "exemple.fr");
    }

    #[test]
    fn une_entree_a_l_identifiant_piege_est_ignoree() {
        assert!(profil(&serde_json::json!({"id": "../../x", "nom": "a"})).is_none());
        assert!(profil(&serde_json::json!({"id": "0123456789ab"})).is_some());
    }

    #[test]
    fn un_fichier_importe_ou_refuse() {
        let banc = Banc::neuf();
        let texte = format!(
            "[Interface]\nPrivateKey = {}\nAddress = 10.2.0.2/32\n[Peer]\nPublicKey = {}\nEndpoint = 203.0.113.10:51820\n",
            cle(1),
            cle(2)
        );
        importer(&banc.dossier, &banc.coffre(), "wg", &texte).unwrap();
        assert_eq!(banc.profils()[0].profil.nom, "wg");

        let sans_port = texte.replace(":51820", "");
        let erreur = importer(&banc.dossier, &banc.coffre(), "wg", &sans_port).unwrap_err();
        assert!(erreur.contains("Endpoint"), "{erreur}");
        assert_eq!(banc.profils().len(), 1);
    }
}
