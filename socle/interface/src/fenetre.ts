// Ce que l'appli donne à la fenêtre du socle (Fenetre.svelte), et ce qu'elle reçoit pour ses pages.
import type { Identite, Reglages } from './api';

/** Une famille de pages du menu latéral : son titre, puis ses pages. */
export interface Famille {
  titre: string;
  pages: {
    id: string;
    titre: string;
    /**
     * Une page de travail qui a besoin de largeur (un éditeur et son aperçu côte à côte) : elle dépasse les 1100 px
     * des autres pages, jusqu'à 1760 px.
     */
    large?: boolean;
    /**
     * Une page de travail qui prend toute la largeur de la zone, sans limite (une conversation sur un grand écran).
     * Elle l'emporte sur `large`.
     */
    pleine?: boolean;
    /**
     * Une page de travail qui remplit la hauteur de la fenêtre au lieu de défiler (un éditeur) : un `Panneau etire`
     * ou une `ZoneDepot etire` y prend toute la place qui reste. Se combine avec `large` ou `pleine`.
     */
    pleineHauteur?: boolean;
    /**
     * Une page aux marges et aux écarts réduits, pour rendre la place au contenu (un éditeur). Se combine avec
     * toutes les autres.
     */
    serree?: boolean;
  }[];
}

/** La page demandée est-elle déclarée pleine ? Une page inconnue ne l'est pas. */
export function pagePleine(familles: Famille[], id: string): boolean {
  return familles.some((famille) => famille.pages.some((page) => page.id === id && page.pleine === true));
}

/** La page demandée remplit-elle la hauteur de la fenêtre ? Une page inconnue ne le fait pas. */
export function pagePleineHauteur(familles: Famille[], id: string): boolean {
  return familles.some((famille) => famille.pages.some((page) => page.id === id && page.pleineHauteur === true));
}

/** La page demandée est-elle déclarée serrée ? Une page inconnue ne l'est pas. */
export function pageSerree(familles: Famille[], id: string): boolean {
  return familles.some((famille) => famille.pages.some((page) => page.id === id && page.serree === true));
}

/** La page demandée est-elle déclarée large ? Une page inconnue ne l'est pas. */
export function pageLarge(familles: Famille[], id: string): boolean {
  return familles.some((famille) => famille.pages.some((page) => page.id === id && page.large === true));
}

/**
 * La seule page de travail d'une appli qui n'en a qu'une, ou null. Une telle appli peut la cacher du menu latéral
 * (`retour` de Fenetre) : le Journal et les Paramètres ont alors un bouton qui y ramène.
 */
export function pageSeule(familles: Famille[]): { id: string; titre: string } | null {
  const pages = familles.flatMap((famille) => famille.pages);
  const seule = pages.length === 1 ? pages[0] : undefined;
  return seule ? { id: seule.id, titre: seule.titre } : null;
}

/** La page montrée à l'ouverture : celle que l'appli donne si elle existe, sinon la première de ses familles. */
export function pageDeDepart(familles: Famille[], accueil: string | undefined): string {
  if (accueil && pageExiste(familles, accueil)) return accueil;
  return familles[0]?.pages[0]?.id ?? 'journal';
}

/** La page existe-t-elle dans le menu ? */
export function pageExiste(familles: Famille[], id: string): boolean {
  return familles.some((famille) => famille.pages.some((page) => page.id === id));
}

/**
 * Ce que reçoivent les panneaux de réglages de l'appli dans la page Paramètres (`parametres` de Fenetre). Les valeurs
 * vivent sous la clé `appli` de `reglages.json`, à côté de celles du socle.
 */
export interface ReglagesAppli {
  /** La valeur rangée sous ce nom, ou undefined si elle n'a jamais été enregistrée. */
  lire: (cle: string) => unknown;
  /** Range la valeur sous ce nom et enregistre les réglages ; la ligne d'état le dit. */
  ecrire: (cle: string, valeur: unknown) => void;
  /** Écrit dans la ligne d'état, en rouge pour une erreur. */
  signaler: (texte: string, erreur?: boolean) => void;
}

/** Ce que reçoit chaque page de l'appli. */
export interface Outils {
  /** L'identité de l'appli ; null tant qu'elle n'est pas lue. */
  readonly identite: Identite | null;
  /** Les réglages communs ; null tant qu'ils ne sont pas lus. */
  readonly reglages: Reglages | null;
  /** Écrit dans la ligne d'état, en rouge pour une erreur. */
  signaler: (texte: string, erreur?: boolean) => void;
  /**
   * Ouvre une autre page du menu, d'après son identifiant (une carte de l'accueil qui mène à sa page, par exemple),
   * comme un clic dans le menu latéral : celles de l'appli, « journal » et « parametres ». Rend faux sans rien changer
   * si la page n'existe pas.
   */
  ouvrir: (page: string) => boolean;
}
