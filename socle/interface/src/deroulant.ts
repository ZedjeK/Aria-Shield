// Le menu déroulant (MenuDeroulant.svelte) : le déplacement au clavier entre ses choix, sans le DOM.

/** Un choix du menu déroulant. */
export interface ChoixMenu<T extends string = string> {
  id: T;
  /** Le texte du choix, en casse normale. */
  libelle: string;
  /** Un choix pas encore possible : visible, mais grisé et sauté au clavier. */
  desactive?: boolean;
}

/**
 * L'indice du choix à atteindre depuis `courant` : `1` le suivant, `-1` le précédent (en bouclant), `'premier'` ou
 * `'dernier'`. Les choix désactivés sont sautés ; -1 si aucun choix n'est possible.
 */
export function choixVoisin(
  choix: readonly ChoixMenu[],
  courant: number,
  sens: 1 | -1 | 'premier' | 'dernier',
): number {
  const possibles = choix.map((c, i) => (c.desactive === true ? -1 : i)).filter((i) => i >= 0);
  if (possibles.length === 0) return -1;
  if (sens === 'premier') return possibles[0] ?? -1;
  if (sens === 'dernier') return possibles[possibles.length - 1] ?? -1;
  const position = possibles.indexOf(courant);
  if (position === -1) return (sens === 1 ? possibles[0] : possibles[possibles.length - 1]) ?? -1;
  const suivante = (position + sens + possibles.length) % possibles.length;
  return possibles[suivante] ?? -1;
}
