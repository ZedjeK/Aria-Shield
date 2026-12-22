//! La vérification d'une signature OpenPGP détachée, et rien d'autre : paquets de version 4, clés RSA, SHA-256 ou
//! SHA-512. La clé primaire est épinglée par son empreinte ; une sous-clé ne signe que si la primaire la reconnaît.
//! Le calcul RSA est celui de Windows.

use std::io::Read;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use sha1::{Digest as _, Sha1};
use sha2::{Sha256, Sha512};
use windows::Win32::Security::Cryptography::{
    BCRYPT_KEY_HANDLE, BCRYPT_PAD_PKCS1, BCRYPT_PKCS1_PADDING_INFO, BCRYPT_RSA_ALG_HANDLE,
    BCRYPT_RSAKEY_BLOB, BCRYPT_RSAPUBLIC_BLOB, BCRYPT_RSAPUBLIC_MAGIC, BCRYPT_SHA256_ALGORITHM,
    BCRYPT_SHA512_ALGORITHM, BCryptDestroyKey, BCryptImportKeyPair, BCryptVerifySignature,
};

const INVALIDE: &str = "signature invalide";
const PAQUET_SIGNATURE: u8 = 2;
const PAQUET_CLE: u8 = 6;
const PAQUET_SOUS_CLE: u8 = 14;
const SIGNATURE_DE_DOCUMENT: u8 = 0x00;
const LIAISON_DE_SOUS_CLE: u8 = 0x18;
const REVOCATION_DE_SOUS_CLE: u8 = 0x28;

fn invalide() -> String {
    INVALIDE.to_owned()
}

/// Découpe une suite de paquets en (genre, contenu). Les longueurs partielles ne servent pas aux clés ni aux
/// signatures : elles sont refusées.
fn paquets(mut octets: &[u8]) -> Result<Vec<(u8, &[u8])>, String> {
    let mut lus = Vec::new();
    while let Some((&tete, reste)) = octets.split_first() {
        if tete & 0x80 == 0 {
            return Err(invalide());
        }
        let (genre, longueur, reste) = if tete & 0x40 != 0 {
            let (&premier, reste) = reste.split_first().ok_or_else(invalide)?;
            let (longueur, reste) = match premier {
                0..192 => (usize::from(premier), reste),
                192..224 => {
                    let (&second, reste) = reste.split_first().ok_or_else(invalide)?;
                    (
                        ((usize::from(premier) - 192) << 8) + usize::from(second) + 192,
                        reste,
                    )
                }
                255 => {
                    let (quatre, reste) = reste.split_first_chunk::<4>().ok_or_else(invalide)?;
                    (u32::from_be_bytes(*quatre) as usize, reste)
                }
                _ => return Err(invalide()),
            };
            (tete & 0x3F, longueur, reste)
        } else {
            let taille = match tete & 3 {
                0 => 1,
                1 => 2,
                2 => 4,
                _ => return Err(invalide()),
            };
            let (chiffres, reste) = reste.split_at_checked(taille).ok_or_else(invalide)?;
            let longueur = chiffres.iter().fold(0_usize, |n, o| (n << 8) | usize::from(*o));
            ((tete >> 2) & 0x0F, longueur, reste)
        };
        let (contenu, suite) = reste.split_at_checked(longueur).ok_or_else(invalide)?;
        lus.push((genre, contenu));
        octets = suite;
    }
    Ok(lus)
}

/// Un entier OpenPGP : sa taille en bits sur deux octets, puis ses octets.
fn entier(octets: &[u8]) -> Result<(&[u8], &[u8]), String> {
    let (bits, reste) = octets.split_first_chunk::<2>().ok_or_else(invalide)?;
    let taille = usize::from(u16::from_be_bytes(*bits)).div_ceil(8);
    reste.split_at_checked(taille).ok_or_else(invalide)
}

/// Une clé publique RSA de version 4.
struct Cle<'a> {
    corps: &'a [u8],
    n: &'a [u8],
    e: &'a [u8],
}

impl<'a> Cle<'a> {
    fn lire(corps: &'a [u8]) -> Result<Self, String> {
        let [4, _, _, _, _, algorithme, reste @ ..] = corps else {
            return Err(invalide());
        };
        if !matches!(algorithme, 1 | 3) {
            return Err(invalide());
        }
        let (n, reste) = entier(reste)?;
        let (e, _) = entier(reste)?;
        Ok(Self { corps, n, e })
    }

    /// L'en-tête sous lequel une clé entre dans une empreinte ou une signature.
    fn prefixee(&self) -> Result<Vec<u8>, String> {
        let longueur = u16::try_from(self.corps.len()).map_err(|_| invalide())?;
        let mut octets = vec![0x99];
        octets.extend_from_slice(&longueur.to_be_bytes());
        octets.extend_from_slice(self.corps);
        Ok(octets)
    }

    fn empreinte(&self) -> Result<[u8; 20], String> {
        Ok(Sha1::digest(self.prefixee()?).into())
    }

    /// Les huit derniers octets de l'empreinte.
    fn identifiant(&self) -> Result<[u8; 8], String> {
        let empreinte = self.empreinte()?;
        empreinte.last_chunk::<8>().copied().ok_or_else(invalide)
    }
}

/// Une signature de version 4.
struct Signature<'a> {
    genre: u8,
    hachage: u8,
    /// La partie signée de la signature elle-même.
    signee: &'a [u8],
    gauche: [u8; 2],
    valeur: &'a [u8],
    emetteur: Option<[u8; 8]>,
}

/// L'émetteur annoncé par les sous-paquets : son identifiant (16) ou son empreinte (33).
fn emetteur(mut sous_paquets: &[u8]) -> Option<[u8; 8]> {
    while let Some((&premier, reste)) = sous_paquets.split_first() {
        let (longueur, reste) = match premier {
            0..192 => (usize::from(premier), reste),
            192..255 => {
                let (&second, reste) = reste.split_first()?;
                (
                    ((usize::from(premier) - 192) << 8) + usize::from(second) + 192,
                    reste,
                )
            }
            255 => {
                let (quatre, reste) = reste.split_first_chunk::<4>()?;
                (u32::from_be_bytes(*quatre) as usize, reste)
            }
        };
        let (contenu, suite) = reste.split_at_checked(longueur)?;
        if let Some((&genre, valeur)) = contenu.split_first()
            && matches!(genre & 0x7F, 16 | 33)
            && let Some(huit) = valeur.last_chunk::<8>()
        {
            return Some(*huit);
        }
        sous_paquets = suite;
    }
    None
}

impl<'a> Signature<'a> {
    fn lire(corps: &'a [u8]) -> Result<Self, String> {
        let [4, genre, algorithme, hachage, h1, h2, ..] = *corps else {
            return Err(invalide());
        };
        if !matches!(algorithme, 1 | 3) {
            return Err(invalide());
        }
        let longueur = 6 + usize::from(u16::from_be_bytes([h1, h2]));
        let (signee, reste) = corps.split_at_checked(longueur).ok_or_else(invalide)?;
        let (taille, reste) = reste.split_first_chunk::<2>().ok_or_else(invalide)?;
        let (libres, reste) = reste
            .split_at_checked(usize::from(u16::from_be_bytes(*taille)))
            .ok_or_else(invalide)?;
        let (gauche, reste) = reste.split_first_chunk::<2>().ok_or_else(invalide)?;
        let (valeur, _) = entier(reste)?;
        Ok(Self {
            genre,
            hachage,
            emetteur: emetteur(signee.get(6..).unwrap_or_default()).or_else(|| emetteur(libres)),
            signee,
            gauche: *gauche,
            valeur,
        })
    }

    /// Ce qui suit les données dans le calcul de l'empreinte.
    fn suite(&self) -> Result<Vec<u8>, String> {
        let longueur = u32::try_from(self.signee.len()).map_err(|_| invalide())?;
        let mut octets = self.signee.to_vec();
        octets.extend_from_slice(&[4, 0xFF]);
        octets.extend_from_slice(&longueur.to_be_bytes());
        Ok(octets)
    }
}

enum Calcul {
    Court(Sha256),
    Long(Sha512),
}

impl Calcul {
    fn neuf(hachage: u8) -> Result<Self, String> {
        match hachage {
            8 => Ok(Self::Court(Sha256::new())),
            10 => Ok(Self::Long(Sha512::new())),
            _ => Err(invalide()),
        }
    }

    fn ajouter(&mut self, octets: &[u8]) {
        match self {
            Self::Court(c) => sha2::Digest::update(c, octets),
            Self::Long(c) => sha2::Digest::update(c, octets),
        }
    }

    fn finir(self) -> Vec<u8> {
        match self {
            Self::Court(c) => sha2::Digest::finalize(c).to_vec(),
            Self::Long(c) => sha2::Digest::finalize(c).to_vec(),
        }
    }
}

/// RSA PKCS#1 v1.5, par Windows.
#[allow(unsafe_code)]
fn rsa(cle: &Cle<'_>, hachage: u8, condense: &[u8], valeur: &[u8]) -> Result<(), String> {
    let taille = |o: &[u8]| u32::try_from(o.len()).map_err(|_| invalide());
    let entete = BCRYPT_RSAKEY_BLOB {
        Magic: BCRYPT_RSAPUBLIC_MAGIC,
        BitLength: taille(cle.n)? * 8,
        cbPublicExp: taille(cle.e)?,
        cbModulus: taille(cle.n)?,
        cbPrime1: 0,
        cbPrime2: 0,
    };
    let mut blob = Vec::new();
    for mot in [
        entete.Magic.0,
        entete.BitLength,
        entete.cbPublicExp,
        entete.cbModulus,
        0,
        0,
    ] {
        blob.extend_from_slice(&mot.to_le_bytes());
    }
    blob.extend_from_slice(cle.e);
    blob.extend_from_slice(cle.n);
    // OpenPGP retire les zéros de tête de la signature ; Windows veut la longueur du module.
    let mut signature = vec![0; cle.n.len().checked_sub(valeur.len()).ok_or_else(invalide)?];
    signature.extend_from_slice(valeur);
    let bourrage = BCRYPT_PKCS1_PADDING_INFO {
        pszAlgId: if hachage == 8 {
            BCRYPT_SHA256_ALGORITHM
        } else {
            BCRYPT_SHA512_ALGORITHM
        },
    };
    let mut poignee = BCRYPT_KEY_HANDLE::default();
    // SAFETY : un bloc de clé publique de la forme attendue ; la poignée est détruite ci-dessous.
    unsafe {
        BCryptImportKeyPair(
            BCRYPT_RSA_ALG_HANDLE,
            None,
            BCRYPT_RSAPUBLIC_BLOB,
            &raw mut poignee,
            &blob,
            0,
        )
    }
    .ok()
    .map_err(|_| invalide())?;
    // SAFETY : la clé importée, le condensé, la signature et le bourrage vivent pendant l'appel.
    let verdict = unsafe {
        BCryptVerifySignature(
            poignee,
            Some((&raw const bourrage).cast()),
            condense,
            &signature,
            BCRYPT_PAD_PKCS1,
        )
    };
    // SAFETY : la poignée importée ci-dessus, détruite une seule fois.
    let _ = unsafe { BCryptDestroyKey(poignee) };
    verdict.ok().map_err(|_| invalide())
}

/// La signature `signature` tient-elle sur `donnees`, lues en entier, pour la clé `cle` ?
fn tient(signature: &Signature<'_>, cle: &Cle<'_>, mut donnees: impl Read) -> Result<(), String> {
    let mut calcul = Calcul::neuf(signature.hachage)?;
    let mut tampon = vec![0_u8; 64 * 1024];
    loop {
        let lus = donnees
            .read(&mut tampon)
            .map_err(|e| format!("fichier illisible : {e}"))?;
        match tampon.get(..lus) {
            Some(morceau) if !morceau.is_empty() => calcul.ajouter(morceau),
            _ => break,
        }
    }
    calcul.ajouter(&signature.suite()?);
    let condense = calcul.finir();
    if !condense.starts_with(&signature.gauche) {
        return Err(invalide());
    }
    rsa(cle, signature.hachage, &condense, signature.valeur)
}

/// Le contenu d'un bloc « ASCII armor », ou les octets tels quels s'ils sont déjà en binaire.
fn sans_armure(octets: &[u8]) -> Result<Vec<u8>, String> {
    if octets.first().is_some_and(|o| o & 0x80 != 0) {
        return Ok(octets.to_vec());
    }
    let texte = std::str::from_utf8(octets).map_err(|_| invalide())?;
    let base64: String = texte
        .lines()
        .map(str::trim)
        .skip_while(|l| !l.starts_with("-----BEGIN PGP"))
        .skip(1)
        .skip_while(|l| l.contains(':'))
        .take_while(|l| !l.starts_with('=') && !l.starts_with("-----END"))
        .collect();
    BASE64_STANDARD.decode(base64).map_err(|_| invalide())
}

/// La sous-clé `identifiant` de la primaire `primaire`, si la primaire la reconnaît et ne l'a pas révoquée.
fn sous_cle<'a>(
    paquets: &[(u8, &'a [u8])],
    primaire: &Cle<'a>,
    identifiant: [u8; 8],
) -> Result<Cle<'a>, String> {
    let mut rang = paquets.iter();
    while let Some(&(genre, corps)) = rang.next() {
        if genre != PAQUET_SOUS_CLE {
            continue;
        }
        let Ok(candidate) = Cle::lire(corps) else {
            continue;
        };
        if candidate.identifiant()? != identifiant {
            continue;
        }
        let mut liee = primaire.prefixee()?;
        liee.extend_from_slice(&candidate.prefixee()?);
        let mut reconnue = false;
        for (_, corps) in rang.clone().take_while(|(g, _)| *g == PAQUET_SIGNATURE) {
            let Ok(liaison) = Signature::lire(corps) else {
                continue;
            };
            if liaison.genre == REVOCATION_DE_SOUS_CLE && tient(&liaison, primaire, liee.as_slice()).is_ok() {
                return Err("la clé de signature a été révoquée".to_owned());
            }
            if liaison.genre == LIAISON_DE_SOUS_CLE && tient(&liaison, primaire, liee.as_slice()).is_ok() {
                reconnue = true;
            }
        }
        return reconnue.then_some(candidate).ok_or_else(invalide);
    }
    Err(invalide())
}

/// Vérifie la signature détachée `signature` de `donnees` avec le trousseau `trousseau`, dont la clé primaire doit
/// avoir l'empreinte `epinglee`.
///
/// # Errors
/// La clé n'est pas l'attendue, ou la signature ne tient pas.
pub fn verifier(
    trousseau: &[u8],
    epinglee: [u8; 20],
    signature: &[u8],
    donnees: impl Read,
) -> Result<(), String> {
    let trousseau = sans_armure(trousseau)?;
    let paquets_cle = paquets(&trousseau)?;
    let signature = sans_armure(signature)?;
    let paquets_signature = paquets(&signature)?;
    let [(PAQUET_SIGNATURE, corps)] = paquets_signature.as_slice() else {
        return Err(invalide());
    };
    let signee = Signature::lire(corps)?;
    if signee.genre != SIGNATURE_DE_DOCUMENT {
        return Err(invalide());
    }
    let identifiant = signee.emetteur.ok_or_else(invalide)?;

    // La primaire épinglée, et les paquets jusqu'à la clé suivante.
    let debut = paquets_cle
        .iter()
        .position(|(genre, corps)| {
            *genre == PAQUET_CLE
                && Cle::lire(corps)
                    .and_then(|c| c.empreinte())
                    .is_ok_and(|e| e == epinglee)
        })
        .ok_or_else(|| "aucune clé ne correspond à l'empreinte attendue".to_owned())?;
    let fin = paquets_cle
        .iter()
        .skip(debut + 1)
        .position(|(genre, _)| *genre == PAQUET_CLE)
        .map_or(paquets_cle.len(), |p| debut + 1 + p);
    let bloc = paquets_cle.get(debut..fin).ok_or_else(invalide)?;
    let primaire = Cle::lire(bloc.first().ok_or_else(invalide)?.1)?;

    let cle = if primaire.identifiant()? == identifiant {
        primaire
    } else {
        sous_cle(bloc, &primaire, identifiant)?
    };
    tient(&signee, &cle, donnees)
}

/// Une empreinte écrite en 40 chiffres hexadécimaux.
#[must_use]
pub fn empreinte(texte: &str) -> Option<[u8; 20]> {
    let mut octets = [0_u8; 20];
    if texte.len() != 40 {
        return None;
    }
    for (rang, octet) in octets.iter_mut().enumerate() {
        *octet = u8::from_str_radix(texte.get(2 * rang..2 * rang + 2)?, 16).ok()?;
    }
    Some(octets)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une clé jetable fabriquée pour les essais : elle ne protège rien.
    const CLE: &[u8] = include_bytes!("echantillons/cle.gpg");
    const DONNEES: &[u8] = include_bytes!("echantillons/donnees.bin");
    const SIGNATURE: &[u8] = include_bytes!("echantillons/donnees.asc");

    fn primaire() -> [u8; 20] {
        empreinte("E3D1755A002E7A27042FDE37E1CF4B12E0D623E4").unwrap()
    }

    #[test]
    fn une_signature_de_sous_cle_est_acceptee() {
        verifier(CLE, primaire(), SIGNATURE, DONNEES).unwrap();
    }

    #[test]
    fn des_donnees_alterees_sont_refusees() {
        let mut alterees = DONNEES.to_vec();
        *alterees.last_mut().unwrap() ^= 1;
        assert_eq!(
            verifier(CLE, primaire(), SIGNATURE, alterees.as_slice()),
            Err(invalide())
        );
        assert!(verifier(CLE, primaire(), SIGNATURE, &b""[..]).is_err());
    }

    #[test]
    fn une_autre_cle_que_l_epinglee_est_refusee() {
        let autre = empreinte("EF6E286DDA85EA2A4BA7DE684E2C6E8793298290").unwrap();
        assert!(
            verifier(CLE, autre, SIGNATURE, DONNEES)
                .unwrap_err()
                .contains("empreinte attendue")
        );
        // La vraie clé de Tor, embarquée dans l'appli, ne valide pas un fichier signé par une autre.
        let tor = include_bytes!("../../tor/torbrowser-signing-key.gpg");
        assert!(verifier(tor, autre, SIGNATURE, DONNEES).is_err());
    }

    #[test]
    fn une_signature_abimee_ne_fait_rien_paniquer() {
        for longueur in [0, 1, 2, 10, 100] {
            let coupee = SIGNATURE.get(..longueur).unwrap();
            assert!(verifier(CLE, primaire(), coupee, DONNEES).is_err());
            assert!(verifier(CLE.get(..longueur).unwrap(), primaire(), SIGNATURE, DONNEES).is_err());
        }
        assert!(verifier(CLE, primaire(), &[0xC2, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF], DONNEES).is_err());
    }

    #[test]
    fn des_signatures_et_des_cles_abimees_ne_font_rien_paniquer() {
        let signature = sans_armure(SIGNATURE).unwrap();
        let mut refus = 0;
        crate::alea::abimer(&signature, 3_000, |abimee| {
            refus += u32::from(verifier(CLE, primaire(), abimee, DONNEES).is_err());
        });
        assert!(refus > 2_000, "{refus} refus seulement");
        crate::alea::abimer(&sans_armure(CLE).unwrap(), 3_000, |abimee| {
            let _ = verifier(abimee, primaire(), SIGNATURE, DONNEES);
        });
        crate::alea::abimer(DONNEES, 500, |abimees| {
            if abimees != DONNEES {
                assert!(verifier(CLE, primaire(), SIGNATURE, abimees).is_err());
            }
        });
    }

    /// L'installeur de Tor Browser, quand il est là : `ARIA_TOR` désigne son dossier.
    #[test]
    #[ignore = "demande l'installeur de Tor Browser (ARIA_TOR)"]
    fn l_installeur_de_tor_est_bien_signe() {
        let dossier = std::path::PathBuf::from(std::env::var_os("ARIA_TOR").unwrap());
        let installeur = dossier.join("tor-browser-windows-x86_64-portable-15.0.24.exe");
        let signature = std::fs::read(installeur.with_extension("exe.asc")).unwrap();
        let tor = include_bytes!("../../tor/torbrowser-signing-key.gpg");
        let epinglee = empreinte("EF6E286DDA85EA2A4BA7DE684E2C6E8793298290").unwrap();
        let fichier = std::fs::File::open(installeur).unwrap();
        verifier(tor, epinglee, &signature, fichier).unwrap();
    }
}
