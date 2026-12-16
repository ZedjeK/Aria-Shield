import { describe, expect, it } from 'vitest';
import { combinaisonDe, nomDeTouche } from './raccourcis';

const appui = (code: string, mods: Partial<Record<'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey', boolean>> = {}) => ({
  code,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...mods,
});

describe('raccourcis', () => {
  it('écrit la combinaison dans l’ordre du socle', () => {
    expect(combinaisonDe(appui('KeyK', { altKey: true, ctrlKey: true }))).toBe('Ctrl+Alt+K');
    expect(combinaisonDe(appui('F5', { shiftKey: true, ctrlKey: true }))).toBe('Ctrl+Maj+F5');
    expect(combinaisonDe(appui('Space', { metaKey: true, altKey: true }))).toBe('Alt+Win+Espace');
    expect(combinaisonDe(appui('Numpad7', { ctrlKey: true }))).toBe('Ctrl+7');
  });

  it('refuse un appui incomplet ou sans Ctrl, Alt ou Win', () => {
    expect(combinaisonDe(appui('KeyK'))).toBeNull();
    expect(combinaisonDe(appui('KeyK', { shiftKey: true }))).toBeNull();
    expect(combinaisonDe(appui('ControlLeft', { ctrlKey: true }))).toBeNull();
    expect(combinaisonDe(appui('Semicolon', { ctrlKey: true }))).toBeNull();
  });

  it('nomme les touches prises en charge', () => {
    expect(nomDeTouche('Home')).toBe('Début');
    expect(nomDeTouche('F24')).toBe('F24');
    expect(nomDeTouche('F25')).toBeNull();
  });
});
