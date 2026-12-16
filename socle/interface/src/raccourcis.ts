// Module « Raccourcis clavier globaux » : une touche appuyée dans l'interface, écrite comme le socle la lit
// (`Ctrl+Alt+K`). Même ordre, mêmes noms que la crate (src/raccourcis.rs).

/** Les touches acceptées hors lettres, chiffres et F1 à F24 : `KeyboardEvent.code` → nom du socle. */
const TOUCHES: Record<string, string> = {
  Space: 'Espace',
  PageUp: 'PagePréc',
  PageDown: 'PageSuiv',
  End: 'Fin',
  Home: 'Début',
  ArrowLeft: 'Gauche',
  ArrowUp: 'Haut',
  ArrowRight: 'Droite',
  ArrowDown: 'Bas',
  Insert: 'Inser',
  Delete: 'Suppr',
};

/** Ce qu'il faut d'une touche appuyée (un `KeyboardEvent` convient). */
export interface Appui {
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

/** Le nom de la touche, ou null pour une touche seule de modificateur ou non prise en charge. */
export function nomDeTouche(code: string): string | null {
  const lettre = /^Key([A-Z])$/.exec(code);
  if (lettre) return lettre[1] ?? null;
  const chiffre = /^(?:Digit|Numpad)([0-9])$/.exec(code);
  if (chiffre) return chiffre[1] ?? null;
  const fonction = /^F([1-9]|1[0-9]|2[0-4])$/.exec(code);
  if (fonction) return `F${fonction[1]}`;
  return TOUCHES[code] ?? null;
}

/**
 * La combinaison d'un appui (`Ctrl+Maj+F5`), ou null tant qu'elle n'est pas complète ou pas acceptable : une touche
 * prise en charge, et Ctrl, Alt ou Win.
 */
export function combinaisonDe(appui: Appui): string | null {
  const touche = nomDeTouche(appui.code);
  if (touche === null || !(appui.ctrlKey || appui.altKey || appui.metaKey)) return null;
  const morceaux: string[] = [];
  if (appui.ctrlKey) morceaux.push('Ctrl');
  if (appui.altKey) morceaux.push('Alt');
  if (appui.shiftKey) morceaux.push('Maj');
  if (appui.metaKey) morceaux.push('Win');
  morceaux.push(touche);
  return morceaux.join('+');
}
