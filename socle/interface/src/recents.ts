// Les fichiers récents (Appli::fichiers_recents) : ce que les Paramètres proposent, sans le DOM.

/** Les nombres proposés dans les Paramètres. */
export const NOMBRES_RECENTS = [10, 20, 50] as const;

/**
 * Les nombres à proposer : 10, 20 et 50, plus le réglage en cours s'il n'en fait pas partie (écrit à la main dans
 * reglages.json), à sa place dans l'ordre.
 */
export function nombresProposes(actuel: number): number[] {
  const proposes: number[] = [...NOMBRES_RECENTS];
  if (!proposes.includes(actuel)) proposes.push(actuel);
  return proposes.sort((a, b) => a - b);
}
