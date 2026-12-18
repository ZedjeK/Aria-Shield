import { describe, expect, it } from 'vitest';
import { avancer, dimensionner, nouvelleScene, paquetsVises, SAS, type Paquet, type Reglage } from './couloirs';
import type { Niveau } from './protection';

const reglage = (niveau: Niveau): Reglage => ({ niveau, vitesse: 'normale', minimum: 5, maximum: 12 });

/** Une scène vide de 1000 × 640, sans nouvelle arrivée : `hasard` à 0,99 n'en tire aucune. */
function scene(niveau: Niveau, ...paquets: Paquet[]) {
  const s = nouvelleScene();
  dimensionner(s, 1000, 640, reglage(niveau), () => 0.99);
  s.paquets = paquets;
  return s;
}

function rouge(x: number, auPremier: boolean): Paquet {
  return { couloir: 0, x, teinte: 'rouge', allure: 100, vitesse: 100, auPremier, ralenti: false };
}

function jouer(s: ReturnType<typeof scene>, niveau: Niveau, secondes: number) {
  for (let t = 0; t < secondes; t += 0.05) avancer(s, 0.05, reglage(niveau), () => 0.99);
}

const x1 = SAS[0] * 1000;
const x2 = SAS[1] * 1000;

describe('le fond « couloirs »', () => {
  it('montre de 11 à 26 paquets avec les réglages par défaut', () => {
    expect(paquetsVises(reglage('aucun'), 0)).toBe(11);
    expect(paquetsVises(reglage('aucun'), 1)).toBe(26);
  });

  it('arrête au premier sas un rouge qu’il doit arrêter, et le compte', () => {
    const s = scene('resolveur', rouge(x1 - 5, true));
    jouer(s, 'resolveur', 0.2);
    expect(s.paquets).toHaveLength(0);
    expect(s.compteurs).toEqual([1, 0]);
  });

  it('ralentit un rouge en quarantaine avant de l’arrêter au second sas', () => {
    const s = scene('discret', rouge(x2 - 100, false));
    avancer(s, 0.05, reglage('discret'), () => 0.99);
    expect(s.paquets[0]?.ralenti).toBe(true);
    expect(s.paquets[0]?.vitesse).toBeLessThan(100);
    jouer(s, 'discret', 20);
    expect(s.compteurs).toEqual([0, 1]);
  });

  it('sans aucun sas, un rouge sort à droite', () => {
    const s = scene('aucun', rouge(950, true));
    jouer(s, 'aucun', 1);
    expect(s.paquets).toHaveLength(0);
    expect(s.compteurs).toEqual([0, 0]);
    expect(s.eclats.every((e) => e.fuite)).toBe(true);
  });

  it('repart de zéro au compteur quand la protection change', () => {
    const s = scene('resolveur', rouge(x1 - 5, true));
    jouer(s, 'resolveur', 0.2);
    avancer(s, 0.05, reglage('discret'), () => 0.99);
    expect(s.compteurs).toEqual([0, 0]);
  });
});
