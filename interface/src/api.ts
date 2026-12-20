// Les commandes Rust de l'appli que l'interface peut appeler (appli\src\commandes.rs), avec leurs types. Celles du
// socle viennent du paquet aria-interface. Une commande ajoutée ici doit aussi l'être dans appli\build.rs et dans
// appli\capabilities\principale.json.
import { invoke } from '@tauri-apps/api/core';

/** Reste-t-il de la 0.12 quelque chose à retirer hors du dossier de données ? */
export const etatAncienneVersion = (): Promise<boolean> => invoke<boolean>('etat_ancienne_version');

/** Retire la tâche de démarrage, la copie, le dossier système et les clés de la 0.12 ; rend une ligne par retrait. */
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

/** Le blocage des pubs tel que le processus élevé le tient. */
export interface EtatBlocage {
  actif: boolean;
  /** Les secondes de pause restantes, rien hors pause. */
  suspendu: number | null;
  domaines: number | null;
  /** Le dernier téléchargement, en secondes depuis 1970. */
  maj: number | null;
  bloquees: number;
  classement: { nom: string; fois: number }[];
}

/** Ce que le processus élevé dit de la protection ; sans lui (`eleve` faux), rien n'est posé. */
export interface EtatProtection {
  actif: boolean;
  resolveur: boolean;
  eleve: boolean;
  /** Le verrou au démarrage est posé. */
  verrou?: boolean;
  /** L'âge de la dernière poignée de main, en secondes. */
  poigneeDeMain?: number | null;
  recus?: number;
  envoyes?: number;
  blocage?: EtatBlocage;
}

export const etatProtection = (): Promise<EtatProtection> => invoke<EtatProtection>('etat_protection');

/** Ouvre le tunnel du profil actif et pose le kill switch. */
export const proteger = (): Promise<void> => invoke<void>('proteger');

export const deproteger = (): Promise<void> => invoke<void>('deproteger');

/** Passe la protection ouverte sur un autre profil ; au refus, le profil d'avant reste. */
export const basculerProfil = (id: string): Promise<void> => invoke<void>('basculer_profil', { id });

/** Essaie le serveur d'un profil pendant dix secondes, sans route ni kill switch. */
export const testerProfil = (id: string): Promise<void> => invoke<void>('tester_profil', { id });

export const demarrerResolveur = (): Promise<void> => invoke<void>('demarrer_resolveur');

export const arreterResolveur = (): Promise<void> => invoke<void>('arreter_resolveur');

/** Applique les réglages enregistrés du blocage ; `forcer` retélécharge la liste. */
export const appliquerBlocage = (forcer: boolean): Promise<void> => invoke<void>('appliquer_blocage', { forcer });

/** Coupe le blocage `minutes` minutes ; zéro le reprend. */
export const suspendreBlocage = (minutes: number): Promise<void> => invoke<void>('suspendre_blocage', { minutes });

export interface EssaiResolveur {
  resolution: boolean;
  dnssec: boolean;
  /** Windows passe par le résolveur. */
  windows: boolean;
  detail: string;
}

export const testerResolveur = (): Promise<EssaiResolveur> => invoke<EssaiResolveur>('tester_resolveur');

export interface CarteReseau {
  nom: string;
  serveurs: string[];
  /** Elle n'interroge que le résolveur local. */
  aria: boolean;
}

export const cartesReseau = (): Promise<CarteReseau[]> => invoke<CarteReseau[]>('cartes_reseau');

export interface Adresses {
  v4: string | null;
  v6: string | null;
}

/** L'adresse que les sites voient, mesurée chez ipify sans le proxy de Windows. */
export const mesurerIp = (): Promise<Adresses> => invoke<Adresses>('mesurer_ip');

export interface Navigateur {
  nom: string;
  mode: string;
  contourne: boolean;
  impose: boolean;
}

export const lireNavigateurs = (): Promise<Navigateur[]> => invoke<Navigateur[]>('lire_navigateurs');

export type DerniereProtection = 'aucune' | 'dns' | 'discret';

export interface ReglagesShield {
  reprise: boolean;
  derniere: DerniereProtection;
  blocagePubs: boolean;
  listeBlocage: 'petite' | 'grande';
  exceptions: string[];
  verrouDemarrage: boolean;
}

export const lireReglagesShield = (): Promise<ReglagesShield> => invoke<ReglagesShield>('lire_reglages_shield');

export const enregistrerBlocage = (
  actif: boolean,
  liste: 'petite' | 'grande',
  exceptions: string[],
): Promise<ReglagesShield> => invoke<ReglagesShield>('enregistrer_blocage', { actif, liste, exceptions });

export const retenirProtection = (derniere: DerniereProtection): Promise<void> =>
  invoke<void>('retenir_protection', { derniere });

/** Enregistre le réglage du verrou, après avoir vérifié qu'il ne couperait pas le PC au redémarrage. */
export const enregistrerVerrou = (oui: boolean): Promise<ReglagesShield> =>
  invoke<ReglagesShield>('enregistrer_verrou', { oui });

/** Pose ou retire le verrou selon le réglage enregistré (accord de Windows au besoin). */
export const appliquerVerrou = (): Promise<void> => invoke<void>('appliquer_verrou');

export interface EtatTor {
  installee: string | null;
  /** La version livrée avec l'appli. */
  livree: string;
  enMarche: boolean;
}

export const etatTor = (): Promise<EtatTor> => invoke<EtatTor>('etat_tor');

/** Installe le Tor Browser livré avec l'appli, après vérification de sa signature. */
export const installerTor = (): Promise<void> => invoke<void>('installer_tor');

/** La version plus récente, s'il y en a une ; au lancement, seulement si la recherche de mises à jour est activée. */
export const verifierTor = (auLancement: boolean): Promise<{ version: string } | null> =>
  invoke<{ version: string } | null>('verifier_tor', { auLancement });

export const mettreAJourTor = (): Promise<void> => invoke<void>('mettre_a_jour_tor');

export const lancerTor = (): Promise<void> => invoke<void>('lancer_tor');
