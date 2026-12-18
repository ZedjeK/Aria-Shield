//! Reprise des profils VPN de la 0.12 (`vpn-profiles.bin`) : chiffrés par la DPAPI du compte, sans entropie, là où le
//! coffre du socle en met une. Le fichier est lu dans la copie, chaque profil repasse par la validation d'un profil
//! neuf, et les clés vont au coffre. Ni valeur ni nom ne vont au journal.

use std::path::Path;

use aria_coeur::Dossier;
use aria_coeur::reprise::Bilan;
use aria_coeur::secrets::{Coffre, Protection};
use serde::Deserialize;

use crate::profils::{self, saisie::Saisie};

/// La taille au plus de l'ancien fichier : vingt profils tiennent dans quelques Ko.
const TAILLE_MAX: u64 = 256 * 1024;

#[derive(Deserialize)]
struct Carnet {
    #[serde(default)]
    active: String,
    #[serde(default)]
    profiles: Vec<Ancien>,
}

/// Un profil de la 0.12. Ni `Debug` ni affichage : deux champs sont secrets.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Ancien {
    id: String,
    name: String,
    private_key: String,
    preshared_key: String,
    addresses: Vec<String>,
    public_key: String,
    endpoint: String,
    keepalive: u32,
}

impl Ancien {
    fn saisie(self) -> Saisie {
        Saisie {
            nom: self.name.chars().take(profils::saisie::NOM_MAX).collect(),
            cle_privee: self.private_key,
            cle_partagee: self.preshared_key,
            adresses: self.addresses.join(", "),
            cle_publique: self.public_key,
            serveur: self.endpoint,
            entretien: self.keepalive.to_string(),
        }
    }
}

/// Déchiffre ce que la 0.12 a chiffré : la DPAPI du compte, sans entropie.
///
/// # Errors
/// Un autre compte, un autre PC, ou un fichier abîmé.
#[allow(unsafe_code)]
pub fn dechiffrer(chiffre: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
    };
    let entree = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(chiffre.len()).map_err(|_| "fichier trop gros".to_owned())?,
        pbData: chiffre.as_ptr().cast_mut(),
    };
    let mut sortie = CRYPT_INTEGER_BLOB::default();
    // SAFETY : `entree` désigne `chiffre`, lu seulement ; `sortie` est allouée par Windows et libérée ci-dessous.
    unsafe {
        CryptUnprotectData(
            &raw const entree,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &raw mut sortie,
        )
    }
    .map_err(|_| "illisibles avec ce compte Windows".to_owned())?;
    // SAFETY : Windows rend `cbData` octets à cette adresse.
    let clair = unsafe { std::slice::from_raw_parts(sortie.pbData, sortie.cbData as usize) }.to_vec();
    // SAFETY : l'allocation de CryptUnprotectData, libérée une seule fois.
    unsafe { LocalFree(Some(HLOCAL(sortie.pbData.cast()))) };
    Ok(clair)
}

/// Range chaque ancien profil ; rend le nombre repris et le nombre refusé.
fn ranger<P: Protection>(
    dossier: &Dossier,
    coffre: &Coffre<'_, P>,
    clair: &[u8],
) -> Result<(usize, usize), String> {
    let carnet: Carnet = serde_json::from_slice(clair).map_err(|_| "forme inattendue".to_owned())?;
    let (mut repris, mut refuses) = (0, 0);
    let mut actif = None;
    for ancien in carnet.profiles {
        let etait_actif = ancien.id == carnet.active;
        match profils::enregistrer(dossier, coffre, None, &ancien.saisie()) {
            Ok(erreurs) if erreurs.is_empty() => {
                repris += 1;
                if etait_actif {
                    actif = profils::lister(dossier, coffre).pop().map(|v| v.profil.id);
                }
            }
            _ => refuses += 1,
        }
    }
    if let Some(id) = actif {
        profils::choisir(dossier, &id)?;
    }
    Ok((repris, refuses))
}

/// Reprend les profils de la copie, s'il y en a, et le dit au bilan. Un carnet déjà rempli ne reçoit rien.
pub fn reprendre<P: Protection>(
    copie: &Path,
    dossier: &Dossier,
    coffre: &Coffre<'_, P>,
    bilan: &mut Bilan,
    dechiffrer: impl FnOnce(&[u8]) -> Result<Vec<u8>, String>,
) {
    let fichier = copie.join("vpn-profiles.bin");
    let Ok(infos) = std::fs::metadata(&fichier) else {
        return;
    };
    if !profils::lister(dossier, coffre).is_empty() {
        return;
    }
    let repris = if infos.len() > TAILLE_MAX {
        Err("fichier trop gros".to_owned())
    } else {
        std::fs::read(&fichier)
            .map_err(|_| "fichier illisible".to_owned())
            .and_then(|chiffre| dechiffrer(&chiffre))
            .and_then(|clair| ranger(dossier, coffre, &clair))
    };
    match repris {
        Ok((0, 0)) => {}
        Ok((repris, refuses)) => {
            if repris > 0 {
                bilan.repris.push(format!("{repris} profil(s) VPN"));
            }
            if refuses > 0 {
                bilan.non_repris.push(format!(
                    "{refuses} profil(s) VPN incomplet(s) : importe de nouveau leur .conf"
                ));
            }
        }
        Err(raison) => bilan.non_repris.push(format!(
            "profils VPN : {raison}, importe de nouveau tes fichiers .conf"
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;
    use crate::profils::saisie::essais::cle;

    struct Imitation;

    impl Protection for Imitation {
        fn proteger(&self, clair: &[u8]) -> io::Result<Vec<u8>> {
            Ok(clair.iter().map(|o| o ^ 0x5a).collect())
        }
        fn deproteger(&self, chiffre: &[u8]) -> io::Result<Vec<u8>> {
            self.proteger(chiffre)
        }
    }

    fn ancien(id: &str, nom: &str, partagee: &str) -> serde_json::Value {
        serde_json::json!({
            "id": id, "name": nom, "privateKey": cle(1), "presharedKey": partagee,
            "addresses": ["10.2.0.2/32"], "publicKey": cle(2), "endpoint": "203.0.113.10:51820", "keepalive": 25,
        })
    }

    fn banc(carnet: &serde_json::Value) -> (tempfile::TempDir, Dossier, std::path::PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let copie = temp.path().join("copie");
        std::fs::create_dir_all(&copie).unwrap();
        std::fs::write(
            copie.join("vpn-profiles.bin"),
            serde_json::to_vec(carnet).unwrap(),
        )
        .unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        (temp, dossier, copie)
    }

    #[test]
    fn les_profils_et_l_actif_sont_repris_sans_rien_dire_d_eux() {
        let carnet = serde_json::json!({
            "active": "bbbbbbbbbbbb",
            "profiles": [ancien("aaaaaaaaaaaa", "Maison", ""), ancien("bbbbbbbbbbbb", "Suisse", &cle(3))],
        });
        let (_temp, dossier, copie) = banc(&carnet);
        let coffre = Coffre::du_dossier(&dossier, &Imitation);
        let mut bilan = Bilan::default();
        reprendre(&copie, &dossier, &coffre, &mut bilan, |c| Ok(c.to_vec()));
        let profils = profils::lister(&dossier, &coffre);
        assert_eq!(profils.len(), 2);
        assert!(profils.iter().all(|p| p.complet));
        assert!(
            profils
                .iter()
                .any(|p| p.actif && p.profil.nom == "Suisse" && p.profil.cle_partagee)
        );
        let dit = format!("{:?} {:?}", bilan.repris, bilan.non_repris);
        assert!(
            dit.contains("2 profil(s)") && !dit.contains("Suisse") && !dit.contains(&cle(1)),
            "{dit}"
        );
    }

    #[test]
    fn un_profil_incomplet_ou_un_fichier_illisible_se_dit() {
        let mut casse = ancien("aaaaaaaaaaaa", "Cassé", "");
        casse["endpoint"] = serde_json::Value::from("sans port");
        let (_temp, dossier, copie) = banc(&serde_json::json!({ "profiles": [casse] }));
        let coffre = Coffre::du_dossier(&dossier, &Imitation);
        let mut bilan = Bilan::default();
        reprendre(&copie, &dossier, &coffre, &mut bilan, |c| Ok(c.to_vec()));
        assert!(bilan.repris.is_empty() && bilan.non_repris[0].starts_with("1 profil(s)"));
        let mut bilan = Bilan::default();
        reprendre(&copie, &dossier, &coffre, &mut bilan, |_| {
            Err("illisibles avec ce compte Windows".to_owned())
        });
        assert!(bilan.non_repris[0].contains(".conf"));
    }

    #[test]
    fn la_dpapi_sans_entropie_relit_ce_qu_elle_a_chiffre() {
        use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CryptProtectData};
        let clair = b"exemple";
        let entree = CRYPT_INTEGER_BLOB {
            cbData: 7,
            pbData: clair.as_ptr().cast_mut(),
        };
        let mut sortie = CRYPT_INTEGER_BLOB::default();
        #[allow(unsafe_code)]
        // SAFETY : entrée locale, sortie allouée par Windows.
        unsafe { CryptProtectData(&raw const entree, None, None, None, None, 0, &raw mut sortie) }.unwrap();
        #[allow(unsafe_code)]
        // SAFETY : Windows rend `cbData` octets à cette adresse.
        let chiffre = unsafe { std::slice::from_raw_parts(sortie.pbData, sortie.cbData as usize) }.to_vec();
        assert_eq!(dechiffrer(&chiffre).unwrap(), clair);
        assert!(dechiffrer(b"pas chiffre").is_err());
    }
}
