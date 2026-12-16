// Ce que l'interface dit de la protection, d'après son niveau. Aucune mesure ici : le métier fournira le niveau.
import type { Pastille } from 'aria-interface';

/** Aucun sas, le résolveur seul, ou le mode Discret (résolveur, tunnel et kill switch). */
export type Niveau = 'aucun' | 'resolveur' | 'discret';

/** Les deux sas, dans l'ordre du trajet : le résolveur, puis le kill switch. Chacun est-il fermé ? */
export function sasActifs(niveau: Niveau): readonly [boolean, boolean] {
  return [niveau !== 'aucun', niveau === 'discret'];
}

/** Le mot en grand sur l'Accueil, et ce qu'il veut dire. */
export function titreDuNiveau(niveau: Niveau): { mot: string; explication: string } {
  switch (niveau) {
    case 'discret':
      return {
        mot: 'PROTÉGÉ',
        explication: 'Tunnel WireGuard ouvert, kill switch armé, DNS résolu chez toi à travers le tunnel.',
      };
    case 'resolveur':
      return {
        mot: 'DNS PROTÉGÉ',
        explication: 'Windows passe par ton résolveur. Ton IP reste visible tant que le VPN n’est pas activé.',
      };
    case 'aucun':
      return {
        mot: 'NON PROTÉGÉ',
        explication: 'Ton trafic sort en clair par ta box. Active la protection, ou démarre au moins le résolveur.',
      };
  }
}

/** Les pastilles du haut de la fenêtre. */
export function pastillesDuNiveau(niveau: Niveau): Pastille[] {
  const [resolveur, discret] = sasActifs(niveau);
  const pastille = (nom: string, actif: boolean, oui: string, non: string): Pastille => ({
    nom,
    detail: actif ? oui : non,
    ton: actif ? 'actif' : 'repos',
  });
  return [
    pastille('Résolveur', resolveur, 'actif', 'arrêté'),
    pastille('Tunnel', discret, 'ouvert', 'fermé'),
    pastille('Kill switch', discret, 'armé', 'inactif'),
  ];
}

/** Une ligne « Moteurs » de l'Accueil, qui mène à sa page. */
export interface Moteur {
  page: 'resolveur' | 'vpn' | 'fantome' | 'tests';
  nom: string;
  actif: boolean;
  detail: string;
}

export function moteurs(niveau: Niveau): Moteur[] {
  const [resolveur, discret] = sasActifs(niveau);
  return [
    { page: 'resolveur', nom: 'Unbound', actif: resolveur, detail: resolveur ? 'résout pour Windows' : 'arrêté' },
    { page: 'vpn', nom: 'WireGuard', actif: discret, detail: discret ? 'tunnel ouvert' : 'profil prêt' },
    { page: 'vpn', nom: 'Kill switch', actif: discret, detail: discret ? 'filtres actifs' : 'inactif' },
    { page: 'fantome', nom: 'Tor Browser', actif: false, detail: 'prêt' },
    { page: 'tests', nom: 'Fuites', actif: discret, detail: discret ? 'IPv4 et IPv6 étanches' : 'vérifiées à l’activation' },
  ];
}
