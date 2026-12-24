import { describe, expect, it } from 'vitest';
import { age, comparer, derniereDe, dnsReste, taille, moteurs, pastillesDuNiveau, sasActifs, titreDuNiveau } from './protection';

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

  it('ne dit pas que le trafic sort quand le verrou au démarrage coupe tout', () => {
    const bloque = titreDuNiveau('aucun', true);
    expect(bloque.mot).toBe('INTERNET BLOQUÉ');
    expect(bloque.explication).toContain('Tout restaurer');
    expect(bloque.explication).not.toContain('sort en clair');
    expect(titreDuNiveau('aucun', false).mot).toBe('NON PROTÉGÉ');
    expect(titreDuNiveau('discret', true).mot).toBe('PROTÉGÉ');
  });

  it('n’allume que les pastilles de ce qui protège', () => {
    expect(pastillesDuNiveau('resolveur').map((p) => p.ton)).toEqual(['actif', 'repos', 'repos']);
  });

  it('n’annonce aucune fuite vérifiée hors du mode Discret', () => {
    expect(moteurs('resolveur', true, true).find((m) => m.nom === 'Fuites')?.actif).toBe(false);
  });

  it('ne dit prêts que le profil VPN et le Tor Browser qui le sont', () => {
    const detail = (nom: string, profil: boolean | null, tor: boolean | null): string | undefined =>
      moteurs('aucun', profil, tor).find((m) => m.nom === nom)?.detail;
    expect(detail('WireGuard', true, false)).toBe('profil prêt');
    expect(detail('WireGuard', false, true)).toBe('aucun profil choisi');
    expect(detail('Tor Browser', false, true)).toBe('prêt');
    expect(detail('Tor Browser', true, false)).toBe('à installer');
    expect([detail('WireGuard', null, null), detail('Tor Browser', null, null)]).toEqual(['…', '…']);
  });
});

describe('les valeurs du tunnel', () => {
  it('disent l’âge de la poignée de main', () => {
    expect(age(undefined)).toBe('—');
    expect(age(null)).toBe('—');
    expect(age(12)).toBe('il y a 12 s');
    expect(age(200)).toBe('il y a 3 min');
  });

  it('disent la quantité de données à la française', () => {
    expect(taille(0)).toBe('0 octets');
    expect(taille(1536)).toBe('1,5 Ko');
    expect(taille(48 * 1024 * 1024)).toBe('48 Mo');
  });
});

describe('un DNS resté sur Aria', () => {
  const aria = [{ aria: false }, { aria: true }];

  it('se dit quand rien ne tourne alors qu’une protection était en place', () => {
    expect(dnsReste('aucun', 'discret', aria)).toBe(true);
    expect(dnsReste('aucun', 'dns', aria)).toBe(true);
  });

  it('ne se dit ni pendant une protection, ni sans carte sur Aria', () => {
    expect(dnsReste('resolveur', 'dns', aria)).toBe(false);
    expect(dnsReste('discret', 'discret', aria)).toBe(false);
    expect(dnsReste('aucun', 'dns', [{ aria: false }])).toBe(false);
  });

  it('ne se dit pas pour un autre résolveur local, quand Aria n’avait rien en place', () => {
    expect(dnsReste('aucun', 'aucune', aria)).toBe(false);
  });
});

describe('la reprise et les fuites', () => {
  it('retiennent ce qui est en place', () => {
    expect(derniereDe('discret')).toBe('discret');
    expect(derniereDe('resolveur')).toBe('dns');
    expect(derniereDe('aucun')).toBe('aucune');
  });

  it('disent une fuite quand l’adresse d’avant reste visible', () => {
    const avant = { v4: '203.0.113.1', v6: '2001:db8::1' };
    expect(comparer(avant, { v4: '203.0.113.9', v6: null })).toMatchObject({ v4: true, v6: true });
    expect(comparer(avant, { v4: '203.0.113.1', v6: null })).toMatchObject({ v4: false });
    expect(comparer(avant, { v4: '203.0.113.9', v6: '2001:db8::1' })).toMatchObject({ v4: true, v6: false });
    expect(comparer(avant, { v4: null, v6: null }).v4).toBe(false);
  });
});
