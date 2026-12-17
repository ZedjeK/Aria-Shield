import { describe, expect, it } from 'vitest';
import type { Profil } from './api';
import { bilanImport, saisieDe } from './profils';

const PROFIL: Profil = {
  id: '0123456789ab',
  nom: 'Exemple',
  serveur: '203.0.113.10:51820',
  clePublique: 'publique',
  adresses: ['10.2.0.2/32', 'fd00::2/128'],
  entretien: 0,
  clePartagee: true,
  actif: true,
  complet: true,
  ipv6: true,
};

describe('le formulaire d’un profil', () => {
  it('est vide pour un profil neuf', () => {
    expect(Object.values(saisieDe()).every((v) => v === '')).toBe(true);
  });

  it('reprend les valeurs lisibles sans jamais préremplir une clé secrète', () => {
    const saisie = saisieDe(PROFIL);
    expect(saisie.adresses).toBe('10.2.0.2/32, fd00::2/128');
    expect(saisie.entretien).toBe('0');
    expect([saisie.clePrivee, saisie.clePartagee]).toEqual(['', '']);
  });
});

describe('le bilan d’un import', () => {
  const fichier = (reussi: boolean) => ({ fichier: 'a', reussi, message: '', notes: [] });

  it('compte les profils ajoutés', () => {
    expect(bilanImport([fichier(true)])).toEqual({ texte: '1 profil ajouté', erreur: false });
  });

  it('dit les refus et les signale comme une erreur', () => {
    expect(bilanImport([fichier(true), fichier(false), fichier(true)])).toEqual({
      texte: '2 profils ajoutés, 1 fichier refusé',
      erreur: true,
    });
  });
});
