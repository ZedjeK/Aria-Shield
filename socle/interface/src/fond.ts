// Règles du fond animé, communes à toutes les applis Aria. Ce fichier décide s'il tourne, à quelle vitesse, avec
// combien d'éléments, ce qui est tiré au hasard et où en est chaque élément ; le motif, celui de l'appli (prop
// `motif` de Fenetre) ou celui par défaut, ne fait que dessiner un élément à un instant donné.
import type { ReglagesFond, Vitesse } from './api';

export const ELEMENTS_MIN = 1;
export const ELEMENTS_MAX = 12;

/** Coupé : rien n'est dessiné. En pause : il reprend quand la fenêtre revient. Actif : il tourne. */
export type ModeFond = 'coupe' | 'pause' | 'actif';

/**
 * Coupé si le réglage fond.actif est faux ou si Windows demande moins d'animations (prefers-reduced-motion) ;
 * en pause si la fenêtre est cachée ou réduite ; sinon, il tourne.
 */
export function modeFond(reglages: ReglagesFond, fenetreVisible: boolean, animationsSysteme: boolean): ModeFond {
  if (!reglages.actif || !animationsSysteme) return 'coupe';
  return fenetreVisible ? 'actif' : 'pause';
}

/** Le fond ne se redessine pas plus souvent : un décor n'a pas besoin de plus, et chaque image coûte. */
export const IMAGES_PAR_SECONDE = 30;

/**
 * Faut-il redessiner à cet instant (horodatage de `requestAnimationFrame`, en millisecondes), la dernière image datant
 * de `derniere` ? Oui dès qu'un trentième de seconde est passé, à 4 ms près : une image sur deux à 60 Hz, une sur
 * cinq à 144 Hz. La progression suit l'horloge, pas le nombre d'images.
 */
export function imageADessiner(maintenant: number, derniere: number): boolean {
  return maintenant - derniere >= 1000 / IMAGES_PAR_SECONDE - 4;
}

/** Durée d'un passage selon fond.vitesse, en millisecondes : 14 s, 7 s ou 3,5 s. */
export function dureePassage(vitesse: Vitesse): number {
  switch (vitesse) {
    case 'lente':
      return 14_000;
    case 'rapide':
      return 3_500;
    default:
      return 7_000;
  }
}

/** Bornes ramenées entre 1 et 12, et remises dans l'ordre si besoin. */
export function bornes(reglages: ReglagesFond): { minimum: number; maximum: number } {
  const borner = (n: number) =>
    Math.min(ELEMENTS_MAX, Math.max(ELEMENTS_MIN, Number.isFinite(n) ? Math.round(n) : ELEMENTS_MIN));
  const bas = borner(reglages.minimum);
  const haut = borner(reglages.maximum);
  return { minimum: Math.min(bas, haut), maximum: Math.max(bas, haut) };
}

/** Nombre d'éléments d'un passage, tiré au hasard entre minimum et maximum compris. */
export function tirage(reglages: ReglagesFond, hasard: () => number = Math.random): number {
  const { minimum, maximum } = bornes(reglages);
  const n = minimum + Math.floor(hasard() * (maximum - minimum + 1));
  return Math.min(maximum, n);
}

/** Ce qui est tiré au hasard pour un élément, à chaque passage. */
export interface HasardElement {
  /** Hauteur de son passage, en part de la hauteur de la zone : de 0,08 à 0,92. */
  ligne: number;
  /** Départ retardé, en part du passage : de 0 à 0,3 (les éléments ne partent pas tous ensemble). */
  retard: number;
  /** Angle de départ, en radians : de 0 à 2π, pour un motif qui tourne. */
  angle: number;
  /** Sens de rotation : 1 (sens des aiguilles d'une montre) ou -1. */
  sens: 1 | -1;
  /** Trois valeurs libres, de 0 (compris) à 1 (exclu), pour ce que le motif fait varier : forme, face, longueur… */
  valeurs: readonly [number, number, number];
}

/** Un élément d'un passage, tel que le socle le tire. */
export interface ElementTire {
  hasard: HasardElement;
  /** Sa taille, en pixels CSS : de 1,5 à 3. */
  taille: number;
  /** Cyan (sept fois sur dix) ou bleu. */
  cyan: boolean;
}

/** Tire un élément d'un passage. `hasard` rend un nombre de 0 (compris) à 1 (exclu), comme `Math.random`. */
export function tirerElement(hasard: () => number = Math.random): ElementTire {
  return {
    hasard: {
      ligne: 0.08 + hasard() * 0.84,
      retard: hasard() * 0.3,
      angle: hasard() * Math.PI * 2,
      sens: hasard() < 0.5 ? 1 : -1,
      valeurs: [hasard(), hasard(), hasard()],
    },
    taille: 1.5 + hasard() * 1.5,
    cyan: hasard() < 0.7,
  };
}

/** La zone du fond, en pixels du canvas, et le ratio de l'écran (pixels du canvas par pixel CSS). */
export interface ZoneFond {
  largeur: number;
  hauteur: number;
  ratio: number;
}

/** Où en est un élément : sa position en pixels du canvas, et son avancée dans son passage, de 0 à 1. */
export interface Place {
  x: number;
  y: number;
  avance: number;
}

/**
 * Où en est un élément à l'instant `t` du passage (de 0 à 1) : il traverse la zone de gauche à droite, sur sa ligne,
 * en partant un peu avant le bord gauche et en finissant un peu après le bord droit (60 pixels CSS de chaque côté).
 * Rien tant que son départ retardé n'est pas venu.
 */
export function placer(element: ElementTire, t: number, zone: ZoneFond): Place | null {
  const { retard, ligne } = element.hasard;
  const avance = Math.min(1, (t - retard) / (1 - retard));
  if (avance <= 0) return null;
  const marge = 60 * zone.ratio;
  return { x: avance * (zone.largeur + 2 * marge) - marge, y: ligne * zone.hauteur, avance };
}

/** Ce que reçoit le motif d'une appli pour dessiner un élément à un instant donné. */
export interface ElementFond {
  /** Le contexte du canvas, sauvé avant l'appel et restauré après : le motif peut le régler à sa guise. */
  contexte: CanvasRenderingContext2D;
  /** Position de l'élément, en pixels du canvas, sur la traversée de gauche à droite (voir `placer`). */
  x: number;
  y: number;
  /** Taille de l'élément, en pixels du canvas (de 1,5 à 3 pixels CSS, multipliés par `ratio`). */
  taille: number;
  /** Avancée de l'élément dans son passage, de 0 (il part) à 1 (il sort). */
  avance: number;
  /** Sa couleur, tirée dans la palette : cyan ou bleu. */
  couleur: string;
  /** Pixels du canvas par pixel CSS (`devicePixelRatio`) : pour régler une épaisseur ou un écart. */
  ratio: number;
  /** Taille de la zone, en pixels du canvas : pour un motif qui trace son propre chemin. */
  largeur: number;
  hauteur: number;
  /** Ce qui a été tiré au hasard pour l'élément à ce passage, dont l'angle de départ d'un motif qui tourne. */
  hasard: HasardElement;
}

/**
 * Le motif d'une appli : dessine un élément à un instant donné, sans rien garder d'un appel à l'autre. Les règles du
 * fond (coupé, en pause, vitesse, nombre d'éléments, moins d'animations) restent celles du socle.
 */
export type MotifFond = (element: ElementFond) => void;

/** Le motif par défaut : un point qui traverse la zone, avec sa traîne. */
export const motifParDefaut: MotifFond = ({ contexte, x, y, taille, couleur, ratio }) => {
  const traine = 60 * ratio;
  const degrade = contexte.createLinearGradient(x - traine, y, x, y);
  degrade.addColorStop(0, 'transparent');
  degrade.addColorStop(1, couleur);
  contexte.globalAlpha = 0.35;
  contexte.strokeStyle = degrade;
  contexte.lineWidth = taille * 0.6;
  contexte.beginPath();
  contexte.moveTo(x - traine, y);
  contexte.lineTo(x, y);
  contexte.stroke();
  contexte.globalAlpha = 0.6;
  contexte.fillStyle = couleur;
  contexte.beginPath();
  contexte.arc(x, y, taille, 0, Math.PI * 2);
  contexte.fill();
};

/**
 * Dessine les éléments d'un passage à l'instant `t` (de 0 à 1) avec le motif donné, chacun entre `save` et
 * `restore`. Le canvas n'est pas effacé ici. Une erreur du motif remonte à l'appelant.
 */
export function dessinerPassage(
  contexte: CanvasRenderingContext2D,
  elements: readonly ElementTire[],
  t: number,
  zone: ZoneFond,
  couleurs: { cyan: string; bleu: string },
  motif: MotifFond,
): void {
  for (const element of elements) {
    const place = placer(element, t, zone);
    if (!place) continue;
    contexte.save();
    try {
      motif({
        contexte,
        ...place,
        taille: element.taille * zone.ratio,
        couleur: element.cyan ? couleurs.cyan : couleurs.bleu,
        ratio: zone.ratio,
        largeur: zone.largeur,
        hauteur: zone.hauteur,
        hasard: element.hasard,
      });
    } finally {
      contexte.restore();
    }
  }
}
