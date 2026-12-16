//! Le canal entre l'interface, sans droits, et le processus élevé d'une appli élevée en permanence (décision 0018) :
//! ce qui ne demande pas Windows. Le tube lui-même est dans [`windows`].
//!
//! - **Messages** : quatre octets de longueur (petit-boutiste), puis du JSON. Un message trop long est refusé avant
//!   d'être lu.
//! - **Liste fermée** : le processus élevé ne fait que les opérations déclarées par l'appli, appelées par leur nom.
//!   Chaque opération valide elle-même ses valeurs : la demande vient d'un processus sans droits.
//! - **Ce que ce canal ne fait pas** : ni avancement, ni annulation, ni installation ou mise à jour.

use std::io::{self, Read, Write};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::droits::nom_valide;

#[cfg(windows)]
pub mod windows;

/// La plus grande taille d'un message, en octets.
pub const TAILLE_MAX: usize = 256 * 1024;

/// L'argument qui fait d'un lancement de l'exe le processus élevé, suivi du SID du compte de l'interface.
pub const ARGUMENT_PROCESSUS: &str = "--processus-eleve";

/// Un SID sous forme de texte : « S- », des chiffres et des tirets, rien d'autre.
pub fn sid_valide(sid: &str) -> bool {
    sid.starts_with("S-") && sid.len() <= 184 && sid.bytes().skip(2).all(|c| c.is_ascii_digit() || c == b'-')
}

/// Ce lancement est-il celui du processus élevé ? L'argument doit être le premier ; il rend le SID du compte à servir,
/// ou un refus si la suite n'en est pas un.
pub fn processus_demande<S: AsRef<str>>(arguments: &[S]) -> Option<Result<String, String>> {
    if arguments.first()?.as_ref() != ARGUMENT_PROCESSUS {
        return None;
    }
    Some(match arguments {
        [_, sid] if sid_valide(sid.as_ref()) => Ok(sid.as_ref().to_owned()),
        _ => Err("processus élevé : compte à servir absent ou illisible".to_owned()),
    })
}

/// Ce que l'interface demande.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Demande {
    /// Repris dans la réponse.
    pub id: u64,
    pub operation: String,
    #[serde(default)]
    pub donnees: Value,
}

/// Ce que le processus élevé répond.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reponse {
    pub id: u64,
    pub resultat: Result<Value, String>,
}

/// Le client du tube, vérifié par le processus élevé avant toute lecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    /// Son compte : un réglage de l'utilisateur s'écrit sous `HKEY_USERS\<sid>`, pas dans le `HKCU` du processus
    /// élevé.
    pub sid: String,
}

/// Une opération élevée : elle reçoit le client et la demande, et rend la réponse.
pub type OperationPermanente = fn(&Client, &Value) -> Result<Value, String>;

/// Écrit un message.
///
/// # Errors
/// Le message dépasse [`TAILLE_MAX`], ou le flux ne l'accepte pas.
pub fn ecrire(flux: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let corps = serde_json::to_vec(message).map_err(io::Error::other)?;
    let longueur = u32::try_from(corps.len())
        .ok()
        .filter(|_| corps.len() <= TAILLE_MAX)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "message trop long"))?;
    let mut tout = longueur.to_le_bytes().to_vec();
    tout.extend_from_slice(&corps);
    flux.write_all(&tout)?;
    flux.flush()
}

/// Lit un message ; rien si l'autre côté a fermé entre deux messages.
///
/// # Errors
/// Une longueur au-delà de [`TAILLE_MAX`], un message coupé ou un JSON d'une autre forme.
pub fn lire<T: DeserializeOwned>(flux: &mut impl Read) -> io::Result<Option<T>> {
    let mut entete = [0u8; 4];
    let mut lus = 0;
    while lus < entete.len() {
        let Some(reste) = entete.get_mut(lus..) else { break };
        match flux.read(reste)? {
            0 if lus == 0 => return Ok(None),
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            n => lus += n,
        }
    }
    let longueur = usize::try_from(u32::from_le_bytes(entete)).unwrap_or(usize::MAX);
    if longueur > TAILLE_MAX {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "message trop long"));
    }
    let mut corps = vec![0; longueur];
    flux.read_exact(&mut corps)?;
    serde_json::from_slice(&corps)
        .map(Some)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Fait l'opération demandée, si elle est dans la liste.
pub fn traiter(operations: &[(&str, OperationPermanente)], client: &Client, demande: &Demande) -> Reponse {
    let trouvee = operations
        .iter()
        .find(|(nom, _)| nom_valide(nom) && *nom == demande.operation);
    let resultat = match trouvee {
        Some((_, operation)) => operation(client, &demande.donnees),
        None => Err("opération refusée : elle n'est pas dans la liste de l'appli".to_owned()),
    };
    Reponse {
        id: demande.id,
        resultat,
    }
}

/// Répond aux demandes d'un client vérifié, jusqu'à ce qu'il ferme. `noter` reçoit une ligne de journal par demande.
///
/// # Errors
/// Le tube se coupe au milieu d'un message, ou le client envoie autre chose qu'une demande : la connexion s'arrête.
pub fn servir(
    flux: &mut (impl Read + Write),
    operations: &[(&str, OperationPermanente)],
    client: &Client,
    mut noter: impl FnMut(&str),
) -> io::Result<()> {
    while let Some(demande) = lire::<Demande>(flux)? {
        let reponse = traiter(operations, client, &demande);
        // Le nom vient du client : il n'entre au journal que s'il a la forme d'un nom d'opération.
        let nom = if nom_valide(&demande.operation) {
            demande.operation.as_str()
        } else {
            "au nom refusé"
        };
        match &reponse.resultat {
            Ok(_) => noter(&format!("opération {nom} : faite")),
            Err(raison) => noter(&format!("opération {nom} : refusée ou échouée : {raison}")),
        }
        ecrire(flux, &reponse)?;
    }
    Ok(())
}

/// Demande une opération et attend sa réponse.
///
/// # Errors
/// Le canal est coupé, ou ce qui arrive n'est pas la réponse attendue : la connexion ne sert plus. La raison d'un
/// refus de l'opération est, elle, dans le résultat rendu.
pub fn demander(
    flux: &mut (impl Read + Write),
    id: u64,
    operation: &str,
    donnees: Value,
) -> io::Result<Result<Value, String>> {
    let demande = Demande {
        id,
        operation: operation.to_owned(),
        donnees,
    };
    ecrire(flux, &demande)?;
    let reponse = lire::<Reponse>(flux)?.ok_or(io::ErrorKind::UnexpectedEof)?;
    if reponse.id != id {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "le processus élevé a répondu à une autre demande",
        ));
    }
    Ok(reponse.resultat)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use serde_json::json;

    use super::*;

    fn echo(client: &Client, donnees: &Value) -> Result<Value, String> {
        Ok(json!({ "sid": client.sid, "donnees": donnees }))
    }

    const LISTE: &[(&str, OperationPermanente)] = &[("echo", echo)];

    fn client() -> Client {
        Client {
            sid: "S-1-5-21-1".to_owned(),
        }
    }

    fn demande(operation: &str) -> Demande {
        Demande {
            id: 7,
            operation: operation.to_owned(),
            donnees: json!(1),
        }
    }

    /// Un flux à sens unique pour chaque côté.
    struct Flux {
        entree: Cursor<Vec<u8>>,
        sortie: Vec<u8>,
    }

    impl Read for Flux {
        fn read(&mut self, tampon: &mut [u8]) -> io::Result<usize> {
            self.entree.read(tampon)
        }
    }

    impl Write for Flux {
        fn write(&mut self, octets: &[u8]) -> io::Result<usize> {
            self.sortie.write(octets)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn une_operation_de_la_liste_recoit_le_client_verifie() {
        let reponse = traiter(LISTE, &client(), &demande("echo"));
        assert_eq!(reponse.id, 7);
        assert_eq!(reponse.resultat, Ok(json!({ "sid": "S-1-5-21-1", "donnees": 1 })));
    }

    #[test]
    fn une_operation_hors_de_la_liste_est_refusee() {
        for nom in ["autre", "ECHO", "echo\n", ""] {
            assert!(
                traiter(LISTE, &client(), &demande(nom)).resultat.is_err(),
                "{nom:?}"
            );
        }
    }

    #[test]
    fn un_nom_inacceptable_n_entre_pas_au_journal() {
        let mut entree = Vec::new();
        ecrire(&mut entree, &demande("faux\nlancement")).unwrap();
        let mut flux = Flux {
            entree: Cursor::new(entree),
            sortie: Vec::new(),
        };
        let mut lignes = Vec::new();
        servir(&mut flux, LISTE, &client(), |ligne| lignes.push(ligne.to_owned())).unwrap();
        assert_eq!(lignes.len(), 1);
        assert!(!lignes[0].contains("faux"), "{}", lignes[0]);
    }

    #[test]
    fn un_message_trop_long_est_refuse_avant_d_etre_lu() {
        let mut flux = Cursor::new(u32::MAX.to_le_bytes().to_vec());
        let erreur = lire::<Demande>(&mut flux).unwrap_err();
        assert_eq!(erreur.kind(), io::ErrorKind::InvalidData);
        let trop = "x".repeat(TAILLE_MAX);
        assert!(ecrire(&mut Vec::new(), &trop).is_err());
    }

    #[test]
    fn un_message_coupe_ou_d_une_autre_forme_est_refuse() {
        assert!(lire::<Demande>(&mut Cursor::new(Vec::new())).unwrap().is_none());
        assert!(lire::<Demande>(&mut Cursor::new(vec![1, 0])).is_err());
        assert!(lire::<Demande>(&mut Cursor::new(vec![9, 0, 0, 0, b'{'])).is_err());
        let mut intrus = Vec::new();
        ecrire(
            &mut intrus,
            &json!({ "id": 1, "operation": "echo", "chemin": "x" }),
        )
        .unwrap();
        assert!(lire::<Demande>(&mut Cursor::new(intrus)).is_err());
    }

    #[test]
    fn seul_un_premier_argument_suivi_d_un_sid_fait_le_processus_eleve() {
        assert_eq!(processus_demande::<&str>(&[]), None);
        assert_eq!(processus_demande(&["--silencieux", ARGUMENT_PROCESSUS]), None);
        assert_eq!(
            processus_demande(&[ARGUMENT_PROCESSUS, "S-1-5-21-1"]),
            Some(Ok("S-1-5-21-1".to_owned()))
        );
        for faux in [
            &[ARGUMENT_PROCESSUS][..],
            &[ARGUMENT_PROCESSUS, r"C:\x"],
            &[ARGUMENT_PROCESSUS, "S-1)(A;;GA;;;WD"],
            &[ARGUMENT_PROCESSUS, "S-1-5", "de trop"],
        ] {
            assert!(processus_demande(faux).is_some_and(|r| r.is_err()), "{faux:?}");
        }
    }

    #[test]
    fn une_reponse_a_une_autre_demande_est_refusee() {
        let mut entree = Vec::new();
        ecrire(
            &mut entree,
            &Reponse {
                id: 2,
                resultat: Ok(json!(1)),
            },
        )
        .unwrap();
        let mut flux = Flux {
            entree: Cursor::new(entree),
            sortie: Vec::new(),
        };
        assert!(demander(&mut flux, 1, "echo", Value::Null).is_err());
    }
}
