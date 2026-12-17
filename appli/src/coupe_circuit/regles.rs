//! Les règles du kill switch, en données : ce qui passe, et le blocage de tout le reste. Elles sont portées une à une
//! de wireguard-windows (MIT, voir appli\ressources\LICENSE-wireguard-windows.txt), comme dans la 0.12.

/// La couche de Windows où un filtre agit : l'ouverture d'une connexion, ou son acceptation, par famille d'adresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Couche {
    SortieV4,
    EntreeV4,
    SortieV6,
    EntreeV6,
}

pub const COUCHES: [Couche; 4] = [
    Couche::SortieV4,
    Couche::EntreeV4,
    Couche::SortieV6,
    Couche::EntreeV6,
];

/// Une condition d'un filtre. Plusieurs conditions sur le même champ valent « ou » ; des champs différents, « et ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    /// L'exe qui pose les règles.
    Application,
    /// Un jeton qui porte les droits d'administrateur.
    Administrateur,
    /// La boucle locale.
    Boucle,
    /// La carte du tunnel, par son LUID.
    Carte(u64),
    Protocole(u8),
    PortLocal(u16),
    PortDistant(u16),
    AdresseDistanteV4(u32),
    AdresseDistanteV6([u8; 16]),
    PrefixeDistantV6([u8; 16], u8),
    PrefixeLocalV6([u8; 16], u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regle {
    pub nom: &'static str,
    pub couche: Couche,
    /// De 0 à 15 : la règle de plus grand poids qui s'applique l'emporte.
    pub poids: u8,
    pub permet: bool,
    pub conditions: Vec<Condition>,
    /// Une autorisation « en dur » : une autre sous-couche ne peut pas l'annuler.
    pub dure: bool,
}

const UDP: u8 = 17;
const ICMPV6: u8 = 58;

/// L'adresse IPv6 dont les seize premiers bits valent `debut` et les seize derniers `fin`.
const fn v6(debut: u16, fin: u16) -> [u8; 16] {
    let [a, b] = debut.to_be_bytes();
    let [c, d] = fin.to_be_bytes();
    [a, b, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, c, d]
}

const LIEN_LOCAL: [u8; 16] = v6(0xfe80, 0);
const SERVEURS_DHCP_DU_LIEN: [u8; 16] = [0xff, 0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 2];
const SERVEURS_DHCP_DU_SITE: [u8; 16] = [0xff, 0x05, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 3];
const ROUTEURS_DU_LIEN: [u8; 16] = v6(0xff02, 2);

fn permis(nom: &'static str, couche: Couche, poids: u8, conditions: Vec<Condition>) -> Regle {
    Regle {
        nom,
        couche,
        poids,
        permet: true,
        conditions,
        dure: false,
    }
}

/// La découverte des voisins (NDP) : sans elle, l'IPv6 du réseau local ne tient plus. `sens` : les couches ouvertes.
fn voisinage(
    regles: &mut Vec<Regle>,
    nom: &'static str,
    genre: u16,
    sens: &[Couche],
    distant: Option<Condition>,
) {
    for &couche in sens {
        // Le type et le code ICMP se lisent dans les champs des ports.
        let mut conditions = vec![
            Condition::Protocole(ICMPV6),
            Condition::PortLocal(genre),
            Condition::PortDistant(0),
        ];
        conditions.extend(distant);
        regles.push(permis(nom, couche, 12, conditions));
    }
}

/// Toutes les règles, pour une carte de tunnel de LUID `carte`.
#[must_use]
pub fn regles(carte: u64, sous_verrou: bool) -> Vec<Regle> {
    use Condition::{
        Administrateur, AdresseDistanteV4, AdresseDistanteV6, Application, Boucle, Carte, PortDistant,
        PortLocal, PrefixeDistantV6, PrefixeLocalV6, Protocole,
    };
    use Couche::{EntreeV4, EntreeV6, SortieV4, SortieV6};

    let mut r = Vec::new();
    for couche in COUCHES {
        r.push(Regle {
            dure: true,
            ..permis("Aria Shield", couche, 15, vec![Application, Administrateur])
        });
        r.push(permis("Boucle locale", couche, 13, vec![Boucle]));
        // Sous le verrou au démarrage, qui bloque dans sa propre sous-couche, le tunnel doit pouvoir passer outre.
        r.push(Regle {
            dure: sous_verrou,
            ..permis("Tunnel", couche, 12, vec![Carte(carte)])
        });
        r.push(Regle {
            permet: false,
            ..permis("Tout le reste", couche, 0, Vec::new())
        });
    }

    // DHCP : la box doit pouvoir donner son adresse au PC.
    let ipv4 = [Protocole(UDP), PortLocal(68), PortDistant(67)];
    let mut demande = ipv4.to_vec();
    demande.push(AdresseDistanteV4(u32::MAX));
    r.push(permis("Demande DHCP", SortieV4, 12, demande));
    r.push(permis("Réponse DHCP", EntreeV4, 12, ipv4.to_vec()));
    r.push(permis(
        "Demande DHCPv6",
        SortieV6,
        12,
        vec![
            Protocole(UDP),
            AdresseDistanteV6(SERVEURS_DHCP_DU_LIEN),
            AdresseDistanteV6(SERVEURS_DHCP_DU_SITE),
            PortDistant(547),
            PrefixeLocalV6(LIEN_LOCAL, 10),
            PortLocal(546),
        ],
    ));
    r.push(permis(
        "Réponse DHCPv6",
        EntreeV6,
        12,
        vec![
            Protocole(UDP),
            PrefixeDistantV6(LIEN_LOCAL, 10),
            PortDistant(547),
            PrefixeLocalV6(LIEN_LOCAL, 10),
            PortLocal(546),
        ],
    ));

    let du_lien = Some(PrefixeDistantV6(LIEN_LOCAL, 10));
    let routeurs = Some(AdresseDistanteV6(ROUTEURS_DU_LIEN));
    voisinage(&mut r, "Sollicitation de routeur", 133, &[SortieV6], routeurs);
    voisinage(&mut r, "Annonce de routeur", 134, &[EntreeV6], du_lien);
    voisinage(
        &mut r,
        "Sollicitation de voisin",
        135,
        &[SortieV6, EntreeV6],
        None,
    );
    voisinage(&mut r, "Annonce de voisin", 136, &[SortieV6, EntreeV6], None);
    voisinage(&mut r, "Redirection", 137, &[EntreeV6], du_lien);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_couche_bloque_tout_ce_qui_n_est_pas_permis() {
        let r = regles(7, false);
        for couche in COUCHES {
            let blocages: Vec<_> = r.iter().filter(|x| x.couche == couche && !x.permet).collect();
            assert_eq!(blocages.len(), 1, "{couche:?}");
            assert_eq!((blocages[0].poids, blocages[0].conditions.len()), (0, 0));
        }
    }

    #[test]
    fn aucune_permission_ne_vaut_pour_tout_le_monde() {
        assert!(
            regles(7, false)
                .iter()
                .filter(|r| r.permet)
                .all(|r| !r.conditions.is_empty() && r.poids >= 12)
        );
    }

    #[test]
    fn le_tunnel_passe_sur_les_quatre_couches_par_sa_carte_seule() {
        let r = regles(7, false);
        let tunnel: Vec<_> = r.iter().filter(|x| x.nom == "Tunnel").collect();
        assert_eq!(tunnel.len(), 4);
        assert!(tunnel.iter().all(|x| x.conditions == vec![Condition::Carte(7)]));
    }

    #[test]
    fn seule_l_appli_elevee_a_une_autorisation_en_dur() {
        for regle in regles(7, false).iter().filter(|r| r.dure) {
            assert_eq!(
                regle.conditions,
                vec![Condition::Application, Condition::Administrateur]
            );
        }
    }

    #[test]
    fn sous_le_verrou_le_tunnel_passe_en_dur_et_lui_seul_en_plus() {
        let dures: Vec<_> = regles(7, true).into_iter().filter(|r| r.dure).collect();
        assert_eq!(dures.len(), 8);
        assert_eq!(dures.iter().filter(|r| r.nom == "Tunnel").count(), 4);
    }

    #[test]
    fn le_compte_des_filtres_est_celui_de_wireguard_windows() {
        // 4 couches × (appli, boucle, tunnel, blocage), 2 DHCP, 2 DHCPv6, 7 NDP.
        assert_eq!(regles(7, false).len(), 16 + 2 + 2 + 7);
    }
}
