// Les commandes Rust de l'appli que l'interface peut appeler (appli\src\commandes.rs), avec leurs types. Celles du
// socle viennent du paquet aria-interface. Une commande ajoutée ici doit aussi l'être dans appli\build.rs et dans
// appli\capabilities\principale.json.
import { invoke } from '@tauri-apps/api/core';

/** Reste-t-il de la 0.12 quelque chose à retirer hors du dossier de données ? */
export const etatAncienneVersion = (): Promise<boolean> => invoke<boolean>('etat_ancienne_version');

/** Retire la tâche de démarrage, la copie et les clés de la 0.12 ; rend une ligne par retrait. */
export const retirerAncienneVersion = (): Promise<string[]> => invoke<string[]>('retirer_ancienne_version');

/** Un profil VPN, sans aucune clé secrète. */
export interface Profil {
  id: string;
  nom: string;
  serveur: string;
  clePublique: string;
  adresses: string[];
  entretien: number;
  clePartagee: boolean;
  actif: boolean;
  complet: boolean;
  ipv6: boolean;
}

/** Ce que le formulaire envoie ; une clé vide garde celle enregistrée. */
export interface Saisie {
  nom: string;
  clePrivee: string;
  clePartagee: string;
  adresses: string;
  clePublique: string;
  serveur: string;
  entretien: string;
}

/** Un message par champ refusé. */
export type Refus = Partial<Record<keyof Saisie, string>>;

export interface Importe {
  fichier: string;
  reussi: boolean;
  message: string;
  notes: string[];
}

export const lireProfils = (): Promise<Profil[]> => invoke<Profil[]>('lire_profils');

/** Ajoute un profil (`id` nul) ou le remplace ; `erreurs` est vide quand il est enregistré. */
export const enregistrerProfil = (id: string | null, saisie: Saisie): Promise<{ erreurs: Refus; profils: Profil[] }> =>
  invoke<{ erreurs: Refus; profils: Profil[] }>('enregistrer_profil', { id, saisie });

/** Importe des fichiers .conf choisis dans la fenêtre « Ouvrir » ; les clés sont lues côté Rust. */
export const importerProfils = (chemins: string[]): Promise<{ fichiers: Importe[]; profils: Profil[] }> =>
  invoke<{ fichiers: Importe[]; profils: Profil[] }>('importer_profils', { chemins });

export const supprimerProfil = (id: string): Promise<Profil[]> => invoke<Profil[]>('supprimer_profil', { id });

export const choisirProfil = (id: string): Promise<Profil[]> => invoke<Profil[]>('choisir_profil', { id });
