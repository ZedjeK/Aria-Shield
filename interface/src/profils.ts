// La logique des profils VPN qui ne dessine rien : la saisie du formulaire et le bilan d'un import.
import type { Importe, Profil, Saisie } from './api';

/** Le formulaire d'un profil : ses valeurs lisibles, et les clés vides (une clé vide garde celle enregistrée). */
export function saisieDe(profil?: Profil): Saisie {
  return {
    nom: profil?.nom ?? '',
    clePrivee: '',
    clePartagee: '',
    adresses: profil?.adresses.join(', ') ?? '',
    clePublique: profil?.clePublique ?? '',
    serveur: profil?.serveur ?? '',
    entretien: profil ? String(profil.entretien) : '',
  };
}

/** La ligne d'état qui suit un import. */
export function bilanImport(fichiers: readonly Importe[]): { texte: string; erreur: boolean } {
  const ajoutes = fichiers.filter((f) => f.reussi).length;
  const refuses = fichiers.length - ajoutes;
  const texte = [
    ajoutes === 1 ? '1 profil ajouté' : `${ajoutes} profils ajoutés`,
    ...(refuses === 0 ? [] : [refuses === 1 ? '1 fichier refusé' : `${refuses} fichiers refusés`]),
  ].join(', ');
  return { texte, erreur: refuses > 0 };
}
