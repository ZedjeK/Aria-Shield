// Les points de couleur : bloc « État » du menu de l'icône, pastilles de l'état en direct.
import type { LigneMenu, Ton } from './api';

/** La couleur du point d'une ligne « État » : la même palette que la pastille de l'icône. */
export function couleurTon(ton: Ton): string {
  switch (ton) {
    case 'actif':
      return 'var(--cyan)';
    case 'attention':
      return 'var(--orange)';
    case 'information':
      return 'var(--bleu)';
    case 'repos':
      return '#3a4d70';
  }
}

/** Une erreur montrée dans le bloc « État », à regarder. */
export function ligneErreur(message: string): LigneMenu {
  return { ton: 'attention', texte: message.charAt(0).toUpperCase() + message.slice(1) };
}

/** Une pastille de l'état en direct, en haut à droite des pages. */
export interface Pastille {
  nom: string;
  detail: string;
  ton: Ton;
  /** Une part de ce que suit la pastille, de 0 à 1 (la mémoire d'une carte graphique) : un fond la montre. */
  remplissage?: number | undefined;
}

/** La part remplie d'une pastille, en pourcentage CSS, bornée à 0-100 % ; rien sans valeur lisible. */
export function partRemplie(remplissage: number | undefined): string | undefined {
  if (remplissage === undefined || !Number.isFinite(remplissage)) return undefined;
  return `${(Math.min(1, Math.max(0, remplissage)) * 100).toFixed(1)}%`;
}
