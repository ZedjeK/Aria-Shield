import { describe, expect, it } from 'vitest';
import { couloir, paquet, SAS, type Passage } from './couloirs';

const largeur = 1000;
/** Un passage à l'avance donnée, placé comme le socle le place. */
function a(avance: number, hasard: Passage['hasard']): Passage {
  return { x: avance * (largeur + 120) - 60, avance, largeur, ratio: 1, hasard };
}
const sain = [0.9, 0, 0] as const;
const arreteAuPremier = [0.1, 0.1, 0] as const;
const arreteAuSecond = [0.1, 0.9, 0] as const;

describe('les paquets du fond', () => {
  it('un paquet sain traverse, quel que soit le niveau', () => {
    expect(paquet(a(0.95, sain), 'discret')).toEqual({ etat: 'sain', x: a(0.95, sain).x });
  });

  it('un rouge éclate au premier sas fermé, puis disparaît', () => {
    expect(paquet(a(0.45, arreteAuPremier), 'resolveur')).toMatchObject({ etat: 'eclat', x: SAS[0] * largeur });
    expect(paquet(a(0.9, arreteAuPremier), 'resolveur')).toEqual({ etat: 'disparu' });
  });

  it('un rouge qui passe le premier sas ralentit entre les deux, puis éclate au second', () => {
    const milieu = paquet(a(0.7, arreteAuSecond), 'discret');
    expect(milieu.etat).toBe('quarantaine');
    if (milieu.etat === 'quarantaine') expect(milieu.x).toBeLessThan(SAS[1] * largeur);
    expect(paquet(a(0.9, arreteAuSecond), 'discret').etat).toBe('eclat');
  });

  it('sans second sas, il traverse', () => {
    expect(paquet(a(0.9, arreteAuSecond), 'resolveur').etat).toBe('rouge');
  });

  it('sans aucun sas, tout sort à droite', () => {
    expect(paquet(a(0.95, arreteAuPremier), 'aucun').etat).toBe('rouge');
  });

  it('un couloir reste dans la zone, même au bord', () => {
    expect(couloir(640, 1, 0.999).y).toBeLessThan(640);
    expect(couloir(100, 1, 0).pas).toBe(20);
  });
});
