// Les commandes Rust de l'appli que l'interface peut appeler (appli\src\commandes.rs), avec leurs types. Celles du
// socle viennent du paquet aria-interface. Une commande ajoutée ici doit aussi l'être dans appli\build.rs et dans
// appli\capabilities\principale.json.
import { invoke } from '@tauri-apps/api/core';

/** Place libre et taille du disque, en octets. */
export interface Espace {
  libre: number;
  total: number;
}

/** Reste-t-il de la 0.12 quelque chose à retirer hors du dossier de données ? */
export const etatAncienneVersion = (): Promise<boolean> => invoke<boolean>('etat_ancienne_version');

/** Retire la tâche de démarrage, la copie et les clés de la 0.12 ; rend une ligne par retrait. */
export const retirerAncienneVersion = (): Promise<string[]> => invoke<string[]>('retirer_ancienne_version');

export const mesurerDisque = (): Promise<Espace> => invoke<Espace>('mesurer_disque');

/** Exemple à retirer : une tâche de 10 secondes, pour vérifier la progression et l'annulation pendant la recette. */
export const essayerTacheLongue = (): Promise<string> => invoke<string>('essayer_tache_longue');
