// Le motif « couloirs » du fond (docs/FICHE.md) : des paquets traversent la zone vers deux sas, le résolveur puis le
// kill switch. Cyan et bleus : les connexions saines, qui passent. Rouges : ce qu'Aria arrête, au premier sas ou,
// après un ralentissement en quarantaine, au second. Le socle tire chaque élément et dit où il en est ; ici, on ne
// fait que le dessiner, sans rien garder d'une image à l'autre.
import type { MotifFond } from 'aria-interface';
import { sasActifs, type Niveau } from './protection';

/** La place des deux sas, en part de la largeur. */
export const SAS = [0.4, 0.72] as const;
/** Le socle fait entrer et sortir un élément à cette distance des bords, en pixels CSS. */
const MARGE = 60;
/** La part des paquets rouges, puis la part de ceux-là que le premier sas arrête. */
const PART_ROUGES = 0.3;
const PART_AU_PREMIER = 0.55;
/** La durée d'un éclat, en part du passage. */
const ECLAT = 0.12;
/** Le moment du passage où la quarantaine finit contre le second sas. */
const FIN_QUARANTAINE = 0.85;
/** Les couleurs que le socle ne donne pas au motif : celles de `--rouge`, `--ambre` et `--texte-2` de son thème. */
const ROUGE = '#ff5c7a';
const RALENTI = '#ff9a7a';
const AMBRE = '#ffd166';
const GRIS = '#93a8c8';

/** Ce qu'il faut savoir d'un passage pour placer un paquet. */
export interface Passage {
  x: number;
  avance: number;
  largeur: number;
  ratio: number;
  hasard: readonly [number, number, number];
}

/** Ce qu'est un paquet à cet instant, et où (en pixels du canvas). */
export type Paquet =
  | { etat: 'sain' | 'rouge' | 'quarantaine'; x: number }
  | { etat: 'eclat'; x: number; age: number }
  | { etat: 'disparu' };

export function paquet({ x, avance, largeur, ratio, hasard }: Passage, niveau: Niveau): Paquet {
  if (hasard[0] >= PART_ROUGES) return { etat: 'sain', x };
  const [premier, second] = sasActifs(niveau);
  const [x1, x2] = [SAS[0] * largeur, SAS[1] * largeur];
  const marge = MARGE * ratio;
  /** L'avance du passage à laquelle le paquet atteint le premier sas. */
  const arrivee = (x1 + marge) / (largeur + 2 * marge);
  const eclat = (ou: number, depuis: number, duree: number): Paquet => {
    const age = (avance - depuis) / duree;
    return age < 1 ? { etat: 'eclat', x: ou, age } : { etat: 'disparu' };
  };
  if (avance < arrivee) return { etat: 'rouge', x };
  if (premier && hasard[1] < PART_AU_PREMIER) return eclat(x1, arrivee, ECLAT);
  if (!second) return { etat: 'rouge', x };
  const butee = x2 - 6 * ratio;
  if (avance >= FIN_QUARANTAINE) return eclat(butee, FIN_QUARANTAINE, 1 - FIN_QUARANTAINE);
  const part = (avance - arrivee) / (FIN_QUARANTAINE - arrivee);
  return { etat: 'quarantaine', x: x1 + (butee - x1) * (1 - (1 - part) ** 2) };
}

/** La hauteur du couloir d'un paquet et son épaisseur, pour une zone de cette hauteur. */
export function couloir(hauteur: number, ratio: number, hasard: number): { y: number; pas: number } {
  const nombre = Math.max(5, Math.min(11, Math.floor(hauteur / (64 * ratio))));
  const pas = hauteur / nombre;
  return { y: (Math.min(nombre - 1, Math.floor(hasard * nombre)) + 0.5) * pas, pas };
}

/**
 * Le motif du fond, qui lit le niveau de protection à chaque image. Le socle ne dessine que des éléments qui passent,
 * et repart de zéro à chaque passage : un décor fixe clignoterait. Le couloir et les sas viennent donc avec chaque
 * paquet, en fondu.
 */
export function motifCouloirs(niveau: () => Niveau): MotifFond {
  return ({ contexte, x, avance, couleur, ratio, largeur, hauteur, hasard }) => {
    const maintenant = niveau();
    const sas = sasActifs(maintenant);
    const { y, pas } = couloir(hauteur, ratio, hasard.valeurs[2]);
    const [x1, x2] = [SAS[0] * largeur, SAS[1] * largeur];
    const p = paquet({ x, avance, largeur, ratio, hasard: hasard.valeurs }, maintenant);
    /** De 0 à 1 puis retour : rien n'apparaît ni ne disparaît d'un coup. */
    const fondu = Math.max(0, Math.min(1, avance * 6, (1 - avance) * 6));

    contexte.lineWidth = ratio;
    contexte.globalAlpha = 0.16 * fondu;
    contexte.strokeStyle = GRIS;
    contexte.beginPath();
    contexte.moveTo(0, y);
    contexte.lineTo(largeur, y);
    contexte.stroke();

    // La quarantaine : le couloir s'ambre tant qu'un paquet y est retenu.
    if (p.etat === 'quarantaine') {
      contexte.globalAlpha = 0.14 * fondu;
      contexte.fillStyle = AMBRE;
      contexte.fillRect(x1, y - pas * 0.3, x2 - x1, pas * 0.6);
    }

    // Les deux cellules de sas du couloir : elles se montrent à l'approche du paquet, pleines si le sas est fermé.
    [x1, x2].forEach((xs, rang) => {
      const ferme = sas[rang] === true;
      const proche = p.etat === 'disparu' ? 0 : Math.max(0, 1 - Math.abs(p.x - xs) / (largeur * 0.2));
      const vu = fondu * (0.3 + 0.7 * proche);
      const [demi, biais, h] = [5 * ratio, 5 * ratio, pas * 0.7];
      contexte.fillStyle = ferme ? couleur : GRIS;
      contexte.strokeStyle = ferme ? couleur : GRIS;
      contexte.beginPath();
      contexte.moveTo(xs - demi, y - h / 2);
      contexte.lineTo(xs + demi, y - h / 2 + biais);
      contexte.lineTo(xs + demi, y + h / 2);
      contexte.lineTo(xs - demi, y + h / 2 - biais);
      contexte.closePath();
      contexte.globalAlpha = (ferme ? 0.45 : 0.06) * vu;
      contexte.fill();
      contexte.globalAlpha = (ferme ? 0.85 : 0.3) * vu;
      contexte.stroke();
    });

    if (p.etat === 'disparu') return;
    if (p.etat === 'eclat') {
      const rayon = (5 + 26 * p.age) * ratio;
      const cote = 3.5 * ratio;
      contexte.globalAlpha = 0.9 * (1 - p.age);
      contexte.fillStyle = ROUGE;
      for (let n = 0; n < 7; n += 1) {
        const angle = n * 0.9 + 0.3;
        contexte.fillRect(p.x + Math.cos(angle) * rayon, y + Math.sin(angle) * rayon, cote, cote);
      }
      return;
    }
    const cote = (p.etat === 'sain' ? 6 : 8) * ratio;
    const traine = 26 * ratio;
    contexte.fillStyle = p.etat === 'sain' ? couleur : p.etat === 'rouge' ? ROUGE : RALENTI;
    contexte.globalAlpha = 0.3 * fondu;
    contexte.fillRect(p.x - cote / 2 - traine, y - ratio, traine, 2 * ratio);
    contexte.globalAlpha = 0.9 * fondu;
    contexte.fillRect(p.x - cote / 2, y - cote / 2, cote, cote);
  };
}
