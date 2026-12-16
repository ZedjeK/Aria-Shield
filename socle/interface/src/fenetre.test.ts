import { describe, expect, it } from 'vitest';
import {
  pageExiste,
  pageLarge,
  pagePleine,
  pagePleineHauteur,
  pageSerree,
  pageSeule,
  type Famille, pageDeDepart } from './fenetre';

const familles: Famille[] = [
  {
    titre: 'Travail',
    pages: [
      { id: 'editeur', titre: 'Éditeur', large: true },
      { id: 'accueil', titre: 'Accueil' },
      { id: 'conversation', titre: 'Conversation', pleine: true, pleineHauteur: true, serree: true },
    ],
  },
  { titre: 'Appli', pages: [{ id: 'journal', titre: 'Journal' }] },
];

describe('pagePleine', () => {
  it('est vraie pour une page déclarée pleine seulement', () => {
    expect(pagePleine(familles, 'conversation')).toBe(true);
    expect(pagePleine(familles, 'editeur')).toBe(false);
    expect(pagePleine(familles, 'journal')).toBe(false);
    expect(pagePleine(familles, 'absente')).toBe(false);
  });
});

describe('pageLarge', () => {
  it('est vraie pour une page déclarée large seulement', () => {
    expect(pageLarge(familles, 'editeur')).toBe(true);
    expect(pageLarge(familles, 'accueil')).toBe(false);
    expect(pageLarge(familles, 'journal')).toBe(false);
  });

  it('est fausse pour une page inconnue ou sans familles', () => {
    expect(pageLarge(familles, 'absente')).toBe(false);
    expect(pageLarge([], 'editeur')).toBe(false);
  });
});

describe('pageSerree', () => {
  it('est vraie pour une page déclarée serrée seulement', () => {
    expect(pageSerree(familles, 'conversation')).toBe(true);
    expect(pageSerree(familles, 'editeur')).toBe(false);
    expect(pageSerree(familles, 'absente')).toBe(false);
  });
});

describe('pageExiste', () => {
  it('dit si une page est dans le menu, quelle que soit sa famille', () => {
    expect(pageExiste(familles, 'accueil')).toBe(true);
    expect(pageExiste(familles, 'journal')).toBe(true);
    expect(pageExiste(familles, 'absente')).toBe(false);
    expect(pageExiste([], 'accueil')).toBe(false);
  });
});

describe('pageSeule', () => {
  it('rend la page quand l\'appli n\'en a qu\'une', () => {
    expect(pageSeule([{ titre: 'Travail', pages: [{ id: 'editeur', titre: 'Éditeur' }] }])).toEqual({
      id: 'editeur',
      titre: 'Éditeur',
    });
  });

  it('rend null avec plusieurs pages, ou aucune', () => {
    expect(pageSeule(familles)).toBeNull();
    expect(pageSeule([])).toBeNull();
    expect(pageSeule([{ titre: 'Travail', pages: [] }])).toBeNull();
  });
});

describe('pagePleineHauteur', () => {
  it('est vraie pour une page déclarée pleine hauteur seulement', () => {
    expect(pagePleineHauteur(familles, 'conversation')).toBe(true);
    expect(pagePleineHauteur(familles, 'editeur')).toBe(false);
    expect(pagePleineHauteur(familles, 'inconnue')).toBe(false);
  });
});

describe('pageDeDepart', () => {
  const familles = [{ titre: 'Création', pages: [{ id: 'scenario', titre: 'Scénario' }, { id: 'plateau', titre: 'Plateau' }] }];

  it('prend la page demandée quand elle existe', () => {
    expect(pageDeDepart(familles, 'plateau')).toBe('plateau');
  });

  it('prend la première sinon, et le journal sans page', () => {
    expect(pageDeDepart(familles, undefined)).toBe('scenario');
    expect(pageDeDepart(familles, 'inconnue')).toBe('scenario');
    expect(pageDeDepart([], 'plateau')).toBe('journal');
  });
});
