import { describe, expect, it } from 'vitest';
import { moteurs, pastillesDuNiveau, sasActifs, titreDuNiveau } from './protection';

describe('le niveau de protection', () => {
  it('ferme les deux sas en mode Discret, le premier seul avec le résolveur', () => {
    expect(sasActifs('discret')).toEqual([true, true]);
    expect(sasActifs('resolveur')).toEqual([true, false]);
    expect(sasActifs('aucun')).toEqual([false, false]);
  });

  it('ne dit « PROTÉGÉ » qu’en mode Discret', () => {
    expect(titreDuNiveau('discret').mot).toBe('PROTÉGÉ');
    expect(titreDuNiveau('resolveur').mot).toBe('DNS PROTÉGÉ');
    expect(titreDuNiveau('aucun').mot).toBe('NON PROTÉGÉ');
  });

  it('n’allume que les pastilles de ce qui protège', () => {
    expect(pastillesDuNiveau('resolveur').map((p) => p.ton)).toEqual(['actif', 'repos', 'repos']);
  });

  it('n’annonce aucune fuite vérifiée hors du mode Discret', () => {
    expect(moteurs('resolveur').find((m) => m.nom === 'Fuites')?.actif).toBe(false);
  });
});
