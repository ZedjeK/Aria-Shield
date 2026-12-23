// Le fond « couloirs » de la 0.12, porté tel quel (docs/FICHE.md). Des paquets partent de la gauche, sur des couloirs,
// vers deux sas. Cyan, bleus et blancs : les connexions saines, qui passent. Rouges : ce qu'Aria arrête ; le premier
// sas (le résolveur) en stoppe une partie, les autres ralentissent en quarantaine et s'arrêtent au second (le kill
// switch). Le dessin suit la protection : deux sas, le résolveur seul, ou aucun.
//
// Il vit dans le décor du motif (`motif.decor`), appelé une fois par image : le socle décide toujours si le fond
// tourne, et les réglages fond.* gardent leur sens. Écart assumé : la scène garde son état d'une image à l'autre.
import type { MotifFond, Vitesse } from 'aria-interface';
import { sasActifs, type Niveau } from './protection';

/** La place des deux sas, en part de la largeur. */
export const SAS = [0.4, 0.72] as const;
/** Vitesse des paquets, en pixels CSS par seconde, à la vitesse « normale ». */
const VITESSE = [70, 140] as const;
/** La part des paquets rouges, puis la part de ceux-là que le premier sas arrête. */
const PART_ROUGES = 0.3;
const PART_AU_PREMIER = 0.55;
/** L'écart visé entre deux couloirs, et leurs bornes. */
const ECART = 64;
const COULOIRS = [5, 11] as const;
/** Les arrivées de paquets par seconde, au plus. */
const ARRIVEES = 5;
/** Un réglage compte de 1 à 12 ; la 0.12 montrait de 10 à 26 paquets. */
const PAQUETS_PAR_ELEMENT = 2.2;
/** Le facteur de chaque réglage de vitesse. */
const FACTEURS: Record<Vitesse, number> = { lente: 0.6, normale: 1, rapide: 1.7 };
/** Les couleurs que le socle ne donne pas au décor : celles de `--rouge`, `--ambre` et `--texte-2` de son thème. */
const ROUGE = '#ff5c7a';
const RALENTI = '#ff9a7a';
const GRIS = '#8197b8';

/** Ce que le fond doit montrer : la protection, et les réglages fond.* de l'utilisateur. */
export interface Reglage {
  niveau: Niveau;
  vitesse: Vitesse;
  minimum: number;
  maximum: number;
}

export interface Paquet {
  couloir: number;
  x: number;
  teinte: 'rouge' | 'cyan' | 'bleu' | 'blanc';
  /** Sa vitesse propre, et celle du moment. */
  allure: number;
  vitesse: number;
  /** Un rouge que le premier sas arrête. */
  auPremier: boolean;
  ralenti: boolean;
}

interface Eclat {
  age: number;
  vie: number;
  x: number;
  couloir: number;
  /** Un rouge sorti à droite, et non arrêté. */
  fuite: boolean;
}

/** Tout ce que le fond garde d'une image à l'autre, en pixels CSS. */
export interface Scene {
  largeur: number;
  hauteur: number;
  couloirs: number;
  paquets: Paquet[];
  eclats: Eclat[];
  /** La lumière de chaque cellule des deux sas, de 0 à 1. */
  chaleur: [number[], number[]];
  compteurs: [number, number];
  vise: number;
  prochainTirage: number;
  horloge: number;
  niveau: Niveau | null;
}

export function nouvelleScene(): Scene {
  return {
    largeur: 0,
    hauteur: 0,
    couloirs: 0,
    paquets: [],
    eclats: [],
    chaleur: [[], []],
    compteurs: [0, 0],
    vise: 0,
    prochainTirage: 0,
    horloge: 0,
    niveau: null,
  };
}

/** Le nombre de paquets visé pour un tirage de `minimum` à `maximum` éléments. */
export function paquetsVises({ minimum, maximum }: Reglage, hasard: number): number {
  return Math.round((minimum + hasard * (maximum - minimum)) * PAQUETS_PAR_ELEMENT);
}

function creer(scene: Scene, x: number, hasard: () => number): Paquet {
  const rouge = hasard() < PART_ROUGES;
  const allure = VITESSE[0] + hasard() * (VITESSE[1] - VITESSE[0]);
  const couloir = Math.floor(hasard() * scene.couloirs);
  const saines = ['cyan', 'cyan', 'bleu', 'blanc'] as const;
  return {
    couloir,
    x,
    teinte: rouge ? 'rouge' : (saines[Math.floor(hasard() * saines.length)] ?? 'cyan'),
    allure,
    vitesse: allure,
    auPremier: rouge && hasard() < PART_AU_PREMIER,
    ralenti: false,
  };
}

/** Adapte la scène à la zone. Au premier appel, des paquets sont déjà en route. */
export function dimensionner(
  scene: Scene,
  largeur: number,
  hauteur: number,
  reglage: Reglage,
  hasard: () => number = Math.random,
): void {
  if (scene.largeur === largeur && scene.hauteur === hauteur) return;
  const premiere = scene.largeur === 0;
  const couloirs = Math.max(COULOIRS[0], Math.min(COULOIRS[1], Math.floor(hauteur / ECART)));
  scene.largeur = largeur;
  scene.hauteur = hauteur;
  scene.couloirs = couloirs;
  scene.chaleur = [new Array<number>(couloirs).fill(0), new Array<number>(couloirs).fill(0)];
  scene.paquets = scene.paquets.filter((p) => p.couloir < couloirs);
  if (premiere) {
    const nombre = paquetsVises(reglage, 0.5);
    for (let i = 0; i < nombre; i += 1) {
      const p = creer(scene, hasard() * largeur, hasard);
      // Un rouge que le premier sas aurait arrêté n'est pas dessiné au-delà de lui.
      if (p.auPremier && reglage.niveau !== 'aucun' && p.x > SAS[0] * largeur) p.x = hasard() * SAS[0] * largeur;
      scene.paquets.push(p);
    }
  }
}

/** Avance la scène de `dt` secondes. */
export function avancer(scene: Scene, dt: number, reglage: Reglage, hasard: () => number = Math.random): void {
  if (scene.niveau !== reglage.niveau) {
    scene.niveau = reglage.niveau;
    scene.compteurs = [0, 0];
  }
  scene.horloge += dt;
  const sas = sasActifs(reglage.niveau);
  const [x1, x2] = [SAS[0] * scene.largeur, SAS[1] * scene.largeur];
  const facteur = FACTEURS[reglage.vitesse];
  const allumer = (rang: 0 | 1, couloir: number, force: number) => {
    scene.chaleur[rang][couloir] = Math.max(scene.chaleur[rang][couloir] ?? 0, force);
  };
  const arreter = (rang: 0 | 1, x: number, couloir: number) => {
    scene.eclats.push({ age: 0, vie: 0.8, x, couloir, fuite: false });
    allumer(rang, couloir, 1);
    scene.compteurs[rang] += 1;
  };

  scene.paquets = scene.paquets.filter((p) => {
    const rouge = p.teinte === 'rouge';
    p.ralenti = false;
    p.vitesse = p.allure;
    // Entre les deux sas, un rouge ralentit jusqu'à presque s'arrêter.
    if (rouge && sas[1] && p.x >= x1 && p.x < x2) {
      const t = (p.x - x1) / (x2 - x1);
      p.vitesse = p.allure * (1 - 0.9 * t * t * (3 - 2 * t));
      p.ralenti = true;
    }
    const suivant = p.x + p.vitesse * facteur * dt;
    for (const [rang, xs] of [
      [0, x1],
      [1, x2],
    ] as const) {
      if (p.x < xs && suivant >= xs && sas[rang]) {
        if (rouge && (rang === 1 || p.auPremier)) {
          arreter(rang, xs, p.couloir);
          return false;
        }
        if (!rouge) allumer(rang, p.couloir, 0.45);
      }
    }
    p.x = suivant;
    if (p.x <= scene.largeur + 24) return true;
    if (rouge) scene.eclats.push({ age: 0, vie: 0.9, x: scene.largeur, couloir: p.couloir, fuite: true });
    return false;
  });

  scene.eclats = scene.eclats.filter((e) => (e.age += dt) <= e.vie);
  for (const cellules of scene.chaleur) {
    cellules.forEach((c, k) => (cellules[k] = Math.max(0, c - dt * 1.6)));
  }
  if (scene.horloge > scene.prochainTirage) {
    scene.vise = paquetsVises(reglage, hasard());
    scene.prochainTirage = scene.horloge + 2.5 + hasard() * 3.5;
  }
  if (scene.paquets.length < scene.vise && hasard() < dt * ARRIVEES * facteur) {
    scene.paquets.push(creer(scene, -14, hasard));
  }
}

function dessiner(
  cx: CanvasRenderingContext2D,
  scene: Scene,
  niveau: Niveau,
  couleurs: { readonly cyan: string; readonly bleu: string },
): void {
  const { largeur, hauteur } = scene;
  const sas = sasActifs(niveau);
  const pas = hauteur / scene.couloirs;
  const y = (couloir: number) => (couloir + 0.5) * pas;
  const [x1, x2] = [SAS[0] * largeur, SAS[1] * largeur];
  const etiquette = (texte: string, x: number, ly: number, couleur: string) => {
    cx.font = '500 10px "IBM Plex Mono", monospace';
    cx.fillStyle = couleur;
    cx.textAlign = 'center';
    cx.fillText(texte, x, ly);
  };

  // La quarantaine : teinte ambre et hachures entre les sas, tant que le second tient.
  if (sas[1]) {
    cx.save();
    cx.fillStyle = 'rgba(255,209,102,.045)';
    cx.fillRect(x1, 0, x2 - x1, hauteur);
    cx.strokeStyle = 'rgba(255,209,102,.07)';
    cx.lineWidth = 1;
    for (let x = x1 - hauteur; x < x2; x += 14) {
      const a = Math.max(x1, x);
      const b = Math.min(x2, x + hauteur);
      cx.beginPath();
      cx.moveTo(a, Math.max(0, hauteur - (a - x)));
      cx.lineTo(b, Math.max(0, hauteur - (b - x)));
      cx.stroke();
    }
    // En bas, à la hauteur des deux autres : en haut, elle passait sur les pastilles de la barre de titre.
    etiquette('QUARANTAINE', (x1 + x2) / 2, hauteur - 14, 'rgba(255,209,102,.75)');
    cx.restore();
  }

  // Les couloirs et leurs repères.
  cx.save();
  cx.strokeStyle = 'rgba(39,64,107,.55)';
  cx.fillStyle = 'rgba(39,64,107,.8)';
  cx.lineWidth = 1;
  for (let k = 0; k < scene.couloirs; k += 1) {
    cx.beginPath();
    cx.moveTo(0, y(k));
    cx.lineTo(largeur, y(k));
    cx.stroke();
    for (let x = 48; x < largeur; x += 96) cx.fillRect(x, y(k) - 2, 1, 4);
  }
  cx.restore();

  // Les sas : une cellule par couloir, qui s'allume quand un paquet la touche, et le compte de ce qu'il a arrêté.
  [x1, x2].forEach((x, rang) => {
    const ferme = sas[rang] === true;
    const h = pas * 0.7;
    for (let k = 0; k < scene.couloirs; k += 1) {
      const chaud = scene.chaleur[rang === 0 ? 0 : 1][k] ?? 0;
      cx.save();
      cx.fillStyle = ferme ? `rgba(125,249,255,${0.18 + 0.6 * chaud})` : 'rgba(129,151,184,.10)';
      cx.strokeStyle = ferme ? `rgba(125,249,255,${0.6 + 0.4 * chaud})` : 'rgba(129,151,184,.28)';
      cx.lineWidth = 1;
      if (ferme && chaud > 0.05) {
        cx.shadowColor = couleurs.cyan;
        cx.shadowBlur = 14 * chaud;
      }
      cx.beginPath();
      cx.moveTo(x - 4, y(k) - h / 2);
      cx.lineTo(x + 4, y(k) - h / 2 + 4);
      cx.lineTo(x + 4, y(k) + h / 2);
      cx.lineTo(x - 4, y(k) + h / 2 - 4);
      cx.closePath();
      cx.fill();
      cx.stroke();
      cx.restore();
    }
    const nom = rang === 0 ? 'RÉSOLVEUR' : 'KILL SWITCH';
    cx.save();
    etiquette(`${nom} · ${scene.compteurs[rang === 0 ? 0 : 1]}`, x, hauteur - 14, ferme ? couleurs.cyan : GRIS);
    cx.restore();
  });

  // Les paquets : de petits carrés biseautés, avec leur traînée.
  for (const p of scene.paquets) {
    const rouge = p.teinte === 'rouge';
    const z = rouge ? 6 : 4.5;
    const couleur = rouge
      ? p.ralenti
        ? RALENTI
        : ROUGE
      : p.teinte === 'bleu'
        ? couleurs.bleu
        : p.teinte === 'blanc'
          ? '#ffffff'
          : couleurs.cyan;
    const [x, py] = [p.x, y(p.couloir)];
    cx.save();
    cx.fillStyle = couleur;
    cx.shadowColor = couleur;
    cx.shadowBlur = rouge ? 10 : 6;
    cx.beginPath();
    cx.moveTo(x - z / 2, py - z / 2);
    cx.lineTo(x + z / 2 - 1.5, py - z / 2);
    cx.lineTo(x + z / 2, py - z / 2 + 1.5);
    cx.lineTo(x + z / 2, py + z / 2);
    cx.lineTo(x - z / 2 + 1.5, py + z / 2);
    cx.lineTo(x - z / 2, py + z / 2 - 1.5);
    cx.closePath();
    cx.fill();
    cx.shadowBlur = 0;
    cx.globalAlpha = 0.35;
    cx.fillRect(x - z / 2 - 9, py - 0.5, 9, 1);
    cx.restore();
  }

  // Les éclats : un rouge arrêté, ou un rouge sorti à droite.
  for (const e of scene.eclats) {
    const k = e.age / e.vie;
    cx.save();
    cx.globalAlpha = 1 - k;
    if (e.fuite) {
      cx.fillStyle = 'rgba(255,92,122,.5)';
      cx.fillRect(largeur - 4, y(e.couloir) - 12, 4, 24);
    } else {
      cx.fillStyle = ROUGE;
      for (let a = 0; a < 7; a += 1) {
        const angle = a * 0.9 + 0.3;
        const rayon = 4 + 24 * k;
        cx.fillRect(e.x + Math.cos(angle) * rayon - 1.5, y(e.couloir) + Math.sin(angle) * rayon - 1.5, 3, 3);
      }
    }
    cx.restore();
  }
}

/** Le motif du fond : tout se dessine dans son décor, les éléments du socle ne servent pas. */
export function motifCouloirs(lire: () => Reglage): MotifFond {
  const scene = nouvelleScene();
  let derniere = 0;
  const motif: MotifFond = () => {};
  motif.decor = ({ contexte, largeur, hauteur, ratio, couleurs }) => {
    const reglage = lire();
    const maintenant = performance.now();
    // Au retour d'une pause, le temps passé n'est pas rattrapé.
    const dt = derniere === 0 ? 0.016 : Math.min(0.05, (maintenant - derniere) / 1000);
    derniere = maintenant;
    contexte.scale(ratio, ratio);
    dimensionner(scene, largeur / ratio, hauteur / ratio, reglage);
    avancer(scene, dt, reglage);
    dessiner(contexte, scene, reglage.niveau, couleurs);
  };
  return motif;
}
