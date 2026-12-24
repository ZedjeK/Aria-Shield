// Ce que l'interface dit de la protection, d'après son niveau. Aucune mesure ici : le métier fournira le niveau.
import type { Pastille } from 'aria-interface';

/** Aucun sas, le résolveur seul, ou le mode Discret (résolveur, tunnel et kill switch). */
export type Niveau = 'aucun' | 'resolveur' | 'discret';

/** Les deux sas, dans l'ordre du trajet : le résolveur, puis le kill switch. Chacun est-il fermé ? */
export function sasActifs(niveau: Niveau): readonly [boolean, boolean] {
  return [niveau !== 'aucun', niveau === 'discret'];
}

/**
 * Le mot en grand sur l'Accueil, et ce qu'il veut dire. Sous le `verrou` au démarrage, sans protection remontée, rien ne
 * sort : le dire autrement ferait croire à une fuite, et cacherait pourquoi Internet ne marche pas.
 */
export function titreDuNiveau(niveau: Niveau, verrou = false): { mot: string; explication: string } {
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
      if (verrou) {
        return {
          mot: 'INTERNET BLOQUÉ',
          explication:
            'Le verrou au démarrage ne laisse rien sortir tant que ta protection n’est pas remontée. Active la protection, ou clique « Tout restaurer » pour retrouver Internet sans elle.',
        };
      }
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

/**
 * Les moteurs, d'après ce qui est là pour de vrai : un profil VPN est-il choisi, Tor Browser est-il installé ? `null`
 * tant que la réponse n'est pas lue.
 */
export function moteurs(niveau: Niveau, profil: boolean | null, torInstalle: boolean | null): Moteur[] {
  const [resolveur, discret] = sasActifs(niveau);
  const selon = (la: boolean | null, oui: string, non: string): string => (la === null ? '…' : la ? oui : non);
  const vpn = discret ? 'tunnel ouvert' : selon(profil, 'profil prêt', 'aucun profil choisi');
  return [
    { page: 'resolveur', nom: 'Unbound', actif: resolveur, detail: resolveur ? 'résout pour Windows' : 'arrêté' },
    { page: 'vpn', nom: 'WireGuard', actif: discret, detail: vpn },
    { page: 'vpn', nom: 'Kill switch', actif: discret, detail: discret ? 'filtres actifs' : 'inactif' },
    { page: 'fantome', nom: 'Tor Browser', actif: false, detail: selon(torInstalle, 'prêt', 'à installer') },
    { page: 'tests', nom: 'Fuites', actif: discret, detail: discret ? 'IPv4 et IPv6 étanches' : 'vérifiées à l’activation' },
  ];
}

/** « il y a 12 s », « il y a 3 min », ou un tiret sans poignée de main. */
export function age(secondes: number | null | undefined): string {
  if (secondes === null || secondes === undefined) return '—';
  return secondes < 120 ? `il y a ${secondes} s` : `il y a ${Math.floor(secondes / 60)} min`;
}

/** Une quantité de données en octets, Ko, Mo ou Go, à la française. */
export function taille(octets: number): string {
  const unites = ['octets', 'Ko', 'Mo', 'Go', 'To'];
  let valeur = octets;
  let rang = 0;
  while (valeur >= 1024 && rang < unites.length - 1) {
    valeur /= 1024;
    rang += 1;
  }
  const chiffres = rang === 0 || valeur >= 10 ? 0 : 1;
  return `${valeur.toFixed(chiffres).replace('.', ',')} ${unites[rang] ?? 'octets'}`;
}

/** Ce qu'on reprendra au prochain lancement, d'après le niveau en place. */
export function derniereDe(niveau: Niveau): 'aucune' | 'dns' | 'discret' {
  return niveau === 'discret' ? 'discret' : niveau === 'resolveur' ? 'dns' : 'aucune';
}

/**
 * Windows interroge-t-il encore le résolveur d'Aria alors qu'il ne tourne plus (plantage, coupure de courant) ? Sans
 * protection retenue, un DNS sur la boucle locale appartient à un autre programme : rien à dire.
 */
export function dnsReste(
  niveau: Niveau,
  derniere: 'aucune' | 'dns' | 'discret',
  cartes: readonly { aria: boolean }[],
): boolean {
  return niveau === 'aucun' && derniere !== 'aucune' && cartes.some((c) => c.aria);
}

/** Le verdict d'une fuite : les sites voient-ils encore l'adresse d'avant ? */
export function comparer(
  avant: { v4: string | null; v6: string | null },
  apres: { v4: string | null; v6: string | null },
): { v4: boolean; v6: boolean; detail: string } {
  const v4 = apres.v4 !== null && apres.v4 !== avant.v4;
  const v6 = apres.v6 === null || apres.v6 !== avant.v6;
  let detail = 'Aucune fuite : les sites voient l’adresse du VPN.';
  if (apres.v4 === null) detail = 'Adresse publique impossible à mesurer en IPv4.';
  else if (!v4) detail = 'Fuite IPv4 : les sites voient encore l’adresse de ta box.';
  else if (!v6) detail = 'Fuite IPv6 : ton adresse IPv6 d’origine est visible.';
  return { v4, v6, detail };
}

/** La date d'une liste, à partir des secondes depuis 1970. */
export function dateDe(secondes: number): string {
  return new Date(secondes * 1000).toLocaleDateString('fr-FR');
}
