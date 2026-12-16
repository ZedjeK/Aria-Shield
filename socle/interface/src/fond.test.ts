import { describe, expect, it } from 'vitest';
import type { ReglagesFond } from './api';
import {
  bornes,
  dessinerPassage,
  dureePassage,
  imageADessiner,
  modeFond,
  placer,
  tirage,
  tirerElement,
  type ElementFond,
  type ElementTire,
} from './fond';

const fond = (r: Partial<ReglagesFond> = {}): ReglagesFond => ({
  actif: true,
  vitesse: 'normale',
  minimum: 2,
  maximum: 5,
  ...r,
});

describe('modeFond', () => {
  it('est coupé si le réglage le désactive', () => {
    expect(modeFond(fond({ actif: false }), true, true)).toBe('coupe');
  });
  it('est coupé si Windows demande moins d’animations', () => {
    expect(modeFond(fond(), true, false)).toBe('coupe');
  });
  it('est en pause quand la fenêtre est cachée', () => {
    expect(modeFond(fond(), false, true)).toBe('pause');
  });
  it('tourne sinon', () => {
    expect(modeFond(fond(), true, true)).toBe('actif');
  });
});

describe('imageADessiner', () => {
  it('redessine à 30 images par seconde au plus, quelle que soit la fréquence de l\'écran', () => {
    // Une seconde d'écran à cette fréquence : combien d'images sont dessinées ?
    const compter = (pas: number) => {
      let derniere = -Infinity;
      let images = 0;
      for (let i = 0; i < Math.round(1000 / pas); i++) {
        const t = i * pas;
        if (imageADessiner(t, derniere)) {
          derniere = t;
          images += 1;
        }
      }
      return images;
    };
    expect(compter(1000 / 60)).toBe(30);
    expect(compter(1000 / 144)).toBeGreaterThanOrEqual(28);
    expect(compter(1000 / 144)).toBeLessThanOrEqual(30);
    expect(compter(1000 / 30)).toBe(30);
  });
});

describe('dureePassage', () => {
  it('suit la vitesse', () => {
    expect(dureePassage('lente')).toBe(14_000);
    expect(dureePassage('normale')).toBe(7_000);
    expect(dureePassage('rapide')).toBe(3_500);
  });
});

describe('bornes et tirage', () => {
  it('ramène les bornes entre 1 et 12 et les remet dans l’ordre', () => {
    expect(bornes(fond({ minimum: 40, maximum: -3 }))).toEqual({ minimum: 1, maximum: 12 });
    expect(bornes(fond({ minimum: 8, maximum: 4 }))).toEqual({ minimum: 4, maximum: 8 });
  });
  it('tire entre minimum et maximum compris', () => {
    expect(tirage(fond(), () => 0)).toBe(2);
    expect(tirage(fond(), () => 0.999_999)).toBe(5);
    expect(tirage(fond({ minimum: 3, maximum: 3 }), () => 0.5)).toBe(3);
  });
});

/** Un hasard qui rend les valeurs données, dans l'ordre, puis recommence. */
const suite = (...valeurs: number[]) => {
  let i = 0;
  return () => valeurs[i++ % valeurs.length] ?? 0;
};

describe('tirerElement', () => {
  it('reste dans ses bornes, au plus bas comme au plus haut', () => {
    const bas = tirerElement(() => 0);
    expect(bas.hasard).toEqual({ ligne: 0.08, retard: 0, angle: 0, sens: 1, valeurs: [0, 0, 0] });
    expect(bas.taille).toBe(1.5);
    expect(bas.cyan).toBe(true);

    const haut = tirerElement(() => 0.999_999);
    expect(haut.hasard.ligne).toBeCloseTo(0.92, 5);
    expect(haut.hasard.retard).toBeCloseTo(0.3, 5);
    expect(haut.hasard.angle).toBeLessThan(Math.PI * 2);
    expect(haut.hasard.angle).toBeCloseTo(Math.PI * 2, 4);
    expect(haut.hasard.sens).toBe(-1);
    expect(haut.taille).toBeCloseTo(3, 5);
    expect(haut.cyan).toBe(false);
  });

  it('tire un angle de départ et des valeurs libres pour chaque élément', () => {
    const e = tirerElement(suite(0.5, 0, 0.25, 0.2, 0.1, 0.2, 0.3, 0, 0));
    expect(e.hasard.angle).toBeCloseTo(Math.PI / 2, 10);
    expect(e.hasard.sens).toBe(1);
    expect(e.hasard.valeurs).toEqual([0.1, 0.2, 0.3]);
  });
});

const element = (r: Partial<ElementTire['hasard']> = {}, e: Partial<ElementTire> = {}): ElementTire => ({
  hasard: { ligne: 0.5, retard: 0.2, angle: 1, sens: 1, valeurs: [0.1, 0.2, 0.3], ...r },
  taille: 2,
  cyan: true,
  ...e,
});

const zone = { largeur: 1000, hauteur: 600, ratio: 2 };

describe('placer', () => {
  it('rien tant que le départ retardé n’est pas venu', () => {
    expect(placer(element(), 0, zone)).toBeNull();
    expect(placer(element(), 0.2, zone)).toBeNull();
  });

  it('traverse la zone de gauche à droite, sur sa ligne, un peu au-delà des bords', () => {
    const marge = 60 * zone.ratio;
    const sansRetard = element({ retard: 0 });
    expect(placer(sansRetard, 0.5, zone)).toEqual({ x: 0.5 * (1000 + 2 * marge) - marge, y: 300, avance: 0.5 });
    expect(placer(sansRetard, 1, zone)).toEqual({ x: 1000 + marge, y: 300, avance: 1 });
  });

  it('compte l’avancée depuis le départ retardé', () => {
    expect(placer(element({ retard: 0.2 }), 0.6, zone)?.avance).toBeCloseTo(0.5, 10);
  });
});

/** Un contexte de canvas factice : il ne compte que save et restore. */
const contexteFactice = () => {
  const appels: string[] = [];
  const contexte = {
    save: () => appels.push('save'),
    restore: () => appels.push('restore'),
  } as unknown as CanvasRenderingContext2D;
  return { contexte, appels };
};

describe('dessinerPassage', () => {
  const couleurs = { cyan: '#7df9ff', bleu: '#5c8bff' };

  it('appelle le motif pour chaque élément parti, avec ce qu’il lui faut', () => {
    const { contexte, appels } = contexteFactice();
    const recus: ElementFond[] = [];
    const parti = element({ retard: 0 }, { cyan: false });
    const pasEncore = element({ retard: 0.3 });
    dessinerPassage(contexte, [parti, pasEncore], 0.25, zone, couleurs, (e) => {
      appels.push('motif');
      recus.push(e);
    });
    expect(appels).toEqual(['save', 'motif', 'restore']);
    expect(recus).toHaveLength(1);
    const recu = recus[0];
    expect(recu?.contexte).toBe(contexte);
    expect(recu?.avance).toBe(0.25);
    expect(recu?.y).toBe(300);
    expect(recu?.taille).toBe(4);
    expect(recu?.couleur).toBe('#5c8bff');
    expect(recu?.ratio).toBe(2);
    expect(recu?.largeur).toBe(1000);
    expect(recu?.hauteur).toBe(600);
    expect(recu?.hasard).toBe(parti.hasard);
  });

  it('restaure le contexte et laisse remonter l’erreur d’un motif', () => {
    const { contexte, appels } = contexteFactice();
    const motif = () => {
      throw new Error('motif cassé');
    };
    expect(() => dessinerPassage(contexte, [element({ retard: 0 })], 0.5, zone, couleurs, motif)).toThrow(
      'motif cassé',
    );
    expect(appels).toEqual(['save', 'restore']);
  });
});
