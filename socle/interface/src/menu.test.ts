import { describe, expect, it } from 'vitest';
import { couleurTon, ligneErreur, partRemplie } from './menu';

describe('menu de l’icône', () => {
  it('donne à chaque ton la couleur de la pastille', () => {
    expect(couleurTon('actif')).toBe('var(--cyan)');
    expect(couleurTon('attention')).toBe('var(--orange)');
    expect(couleurTon('information')).toBe('var(--bleu)');
    expect(couleurTon('repos')).toBe('#3a4d70');
  });

  it('montre une erreur comme une ligne à regarder, avec une majuscule', () => {
    expect(ligneErreur('registre inaccessible')).toEqual({ ton: 'attention', texte: 'Registre inaccessible' });
  });
});

describe('partRemplie', () => {
  it('donne un pourcentage borné', () => {
    expect(partRemplie(0.6)).toBe('60.0%');
    expect(partRemplie(1.4)).toBe('100.0%');
    expect(partRemplie(-1)).toBe('0.0%');
  });

  it('ne donne rien sans valeur lisible', () => {
    expect(partRemplie(undefined)).toBeUndefined();
    expect(partRemplie(Number.NaN)).toBeUndefined();
  });
});
