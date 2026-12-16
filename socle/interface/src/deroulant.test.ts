import { describe, expect, it } from 'vitest';
import { choixVoisin, type ChoixMenu } from './deroulant';

const choix: ChoixMenu[] = [
  { id: 'markdown', libelle: 'Markdown' },
  { id: 'html', libelle: 'HTML', desactive: true },
  { id: 'pdf', libelle: 'PDF' },
  { id: 'texte', libelle: 'Texte' },
];

describe('choixVoisin', () => {
  it('va au suivant et au précédent en sautant les choix désactivés', () => {
    expect(choixVoisin(choix, 0, 1)).toBe(2);
    expect(choixVoisin(choix, 2, -1)).toBe(0);
  });

  it('boucle aux deux bouts', () => {
    expect(choixVoisin(choix, 3, 1)).toBe(0);
    expect(choixVoisin(choix, 0, -1)).toBe(3);
  });

  it('trouve le premier et le dernier choix possibles', () => {
    expect(choixVoisin(choix, -1, 'premier')).toBe(0);
    expect(choixVoisin(choix, -1, 'dernier')).toBe(3);
    expect(choixVoisin([{ id: 'a', libelle: 'A', desactive: true }, ...choix], -1, 'premier')).toBe(1);
  });

  it('part du bon bout quand rien n\'a encore le focus', () => {
    expect(choixVoisin(choix, -1, 1)).toBe(0);
    expect(choixVoisin(choix, -1, -1)).toBe(3);
  });

  it('rend -1 sans choix possible', () => {
    expect(choixVoisin([], -1, 1)).toBe(-1);
    expect(choixVoisin([{ id: 'a', libelle: 'A', desactive: true }], -1, 'premier')).toBe(-1);
  });
});
