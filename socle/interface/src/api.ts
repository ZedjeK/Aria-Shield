// Les commandes Rust du socle que l'interface peut appeler (crate aria-coeur, module fenetre), avec leurs types.
// Une commande ajoutée ici doit aussi l'être dans socle\coeur\src\fenetre\liste.rs et dans la capacité de la
// fenêtre qui l'appelle (capacite-principale.json, capacite-menu.json ou capacite-installation.json). Les commandes
// propres à une appli sont dans l'api.ts de son interface.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export type Vitesse = 'lente' | 'normale' | 'rapide';

export interface ReglagesFond {
  actif: boolean;
  vitesse: Vitesse;
  minimum: number;
  maximum: number;
}

export interface Reglages {
  /** Le numéro du format de reglages.json. */
  format: number;
  fond: ReglagesFond;
  chercherMisesAJour: boolean;
  /** L'assistant de premier lancement a été vu : il ne s'ouvre plus de lui-même. */
  assistantVu: boolean;
  /** Les notifications de Windows (module « notifications ») : décochées, aucune n'est montrée. */
  notifications: boolean;
  /** Les raccourcis globaux choisis (module « raccourcis ») : identifiant → combinaison, vide si désactivé. */
  raccourcis: Record<string, string>;
  /** Le nombre de fichiers récents gardés (module « fichiers », appli qui les déclare), de 1 à 100. */
  fichiersRecents: number;
  /** Les réglages propres à l'appli, sous la clé « appli » du fichier. */
  appli: Record<string, unknown>;
}

export interface Identite {
  nom: string;
  version: string;
  promesse: string;
  enFond: boolean;
  /** Où l'appli s'installe : programme\ dans le dossier de données, ou son dossier réservé. */
  programme: string;
  dossier: string;
  /** Les modules en option activés dans la crate (« fichiers »…). */
  modules: string[];
  /** Les dossiers déclarés une fois pour toutes (`Appli::garder_a_l_effacement`) ; la liste complète : `gardes()`. */
  garder: Garde[];
}

/** Ce que l'effacement des données laisserait en place, ou pourquoi l'appli le refuse. */
export interface AGarder {
  garder: Garde[];
  refus: string | null;
}

/** Relu à chaque appel : les dossiers gardés peuvent dépendre des réglages (`Appli::garder_selon`). */
export const gardes = (): Promise<AGarder> => invoke<AGarder>('socle_gardes');

/** Un dossier du dossier de données gardé à l'effacement. */
export interface Garde {
  nom: string;
  pourquoi: string;
}

export const identite = (): Promise<Identite> => invoke<Identite>('socle_identite');

export const lireReglages = (): Promise<Reglages> => invoke<Reglages>('socle_lire_reglages');

/** Renvoie les réglages vraiment enregistrés : les bornes peuvent avoir été ramenées. */
export const enregistrerReglages = (reglages: Reglages, avant?: Reglages): Promise<Reglages> =>
  invoke<Reglages>('socle_enregistrer_reglages', { reglages, avant });

/** Une opération du journal (journal.json). */
export interface Operation {
  /** RFC 3339, heure locale. */
  date: string;
  type: string;
  bilan: string;
}

/** Les dernières opérations, la plus récente d'abord. */
export const lireJournal = (): Promise<Operation[]> => invoke<Operation[]>('socle_lire_journal');

/** Quitte l'appli, icône de notification comprise. */
export const quitter = (): Promise<void> => invoke<void>('socle_quitter');

/**
 * Le diagnostic à coller dans un signalement de bug (version, build, Windows, WebView2, réglages, 50 dernières lignes
 * du journal) : aucun secret, chemin du profil remplacé par %USERPROFILE%, rien n'est envoyé.
 */
export const diagnostic = (): Promise<string> => invoke<string>('socle_diagnostic');

/** « Démarrer avec Windows », relu dans le registre à chaque appel. */
export const lireDemarrageAuto = (): Promise<boolean> => invoke<boolean>('socle_lire_demarrage_auto');

/** Coche ou décoche « Démarrer avec Windows » ; renvoie l'état relu ensuite. */
export const reglerDemarrageAuto = (actif: boolean): Promise<boolean> =>
  invoke<boolean>('socle_regler_demarrage_auto', { actif });

/** Couleur du point d'une ligne « État » du menu de l'icône. */
export type Ton = 'repos' | 'actif' | 'attention' | 'information';

export interface LigneMenu {
  ton: Ton;
  texte: string;
}

/** Une ligne propre à l'appli dans le menu de l'icône (`Appli::menu_icone`) ; inactive, elle est grisée. */
export interface LigneAppli {
  id: string;
  libelle: string;
  active: boolean;
}

export interface EtatMenu {
  nom: string;
  lignes: LigneMenu[];
  /** Le bloc « Agir sans ouvrir » de l'appli ; vide, il n'est pas montré. */
  agir: LigneAppli[];
  /** Les lignes de l'appli dans « Aller à », avant « Paramètres ». */
  allerA: LigneAppli[];
  demarrageAuto: boolean;
  /** La version disponible : « Voir la mise à jour » n'apparaît qu'avec elle. */
  miseAJour: string | null;
}

export type ActionMenu = 'ouvrir' | 'parametres' | 'miseAJour' | 'quitter';

export const etatMenu = (): Promise<EtatMenu> => invoke<EtatMenu>('socle_etat_menu');

/** Le menu se range, puis l'action se fait. */
export const actionMenu = (action: ActionMenu): Promise<void> => invoke<void>('socle_action_menu', { action });

/** Une ligne propre à l'appli : le menu se range, puis l'appli agit ou la fenêtre s'ouvre sur la page. */
export const actionMenuAppli = (id: string): Promise<void> => invoke<void>('socle_action_menu_appli', { id });

/** La fenêtre du menu prend la hauteur de son contenu. */
export const tailleMenu = (hauteur: number): Promise<void> => invoke<void>('socle_taille_menu', { hauteur });

export interface InfosInstallation {
  nom: string;
  version: string;
  /** programme\ du dossier de données, ou le dossier réservé d'une appli élevée. */
  dossier: string;
  /** Le dossier est réservé aux administrateurs : appli élevée en permanence. */
  reservee: boolean;
  /** Son numéro ; « precedente » quand il ne se lit pas. */
  versionInstallee: string | null;
  /** Où part une version que le socle n'a pas installée ; null sinon. */
  miseDeCote: string | null;
  /** Le raccourci du Bureau qui serait créé ; null si le Bureau est introuvable. */
  raccourci: string | null;
  /** Ce qui est déjà à sa place : rien, un raccourci vers l'appli (mis à jour), ou vers un autre programme (gardé). */
  raccourciExistant: 'absent' | 'a-nous' | 'ailleurs';
}

export const infosInstallation = (): Promise<InfosInstallation> => invoke<InfosInstallation>('socle_infos_installation');

/** Installe, puis l'appli se relance depuis son dossier et ce lancement se ferme : seul un échec revient ici. */
export const installer = (raccourci: boolean): Promise<void> => invoke<void>('socle_installer', { raccourci });

/** Installation refusée : l'appli se ferme. */
export const refuserInstallation = (): Promise<void> => invoke<void>('socle_refuser_installation');

export interface InfosMiseAJour {
  nom: string;
  actuelle: string;
  version: string;
  /** Taille du zip, en octets. */
  taille: number;
}

/** La mise à jour trouvée au lancement ; null s'il n'y en a pas (ou pas encore). */
export const miseAJourDisponible = (): Promise<InfosMiseAJour | null> =>
  invoke<InfosMiseAJour | null>('socle_mise_a_jour_disponible');

/** « Vérifier maintenant » : la version trouvée, ou rien quand l'appli est à jour. */
export const chercherMiseAJour = (): Promise<InfosMiseAJour | null> =>
  invoke<InfosMiseAJour | null>('socle_chercher_mise_a_jour');

/** Ouvre la page de la release dans le navigateur. */
export const voirNotes = (): Promise<void> => invoke<void>('socle_voir_notes');

/** Télécharge, vérifie et installe, puis l'appli se relance : seul un échec revient ici. */
export const installerMiseAJour = (): Promise<void> => invoke<void>('socle_installer_mise_a_jour');

/** Une étape de la désinstallation : ce qu'elle retire, si c'est fait, et le détail. */
export interface EtapeDesinstallation {
  etape: string;
  reussie: boolean;
  bilan: string;
}

export interface BilanDesinstallation {
  etapes: EtapeDesinstallation[];
  /** Le dossier de données. */
  donnees: string;
  /** programme\ ou les données seront supprimés une fois l'appli fermée par fermerApresDesinstallation. */
  aLaFermeture: boolean;
  /** Le dossier de données sera effacé une fois l'appli fermée. */
  donneesEffacees: boolean;
}

/**
 * Retire le démarrage automatique, le raccourci du Bureau s'il pointe vers l'appli, et programme\ (tout de suite, ou
 * une fois l'appli fermée). Les données restent, sauf avec effacerDonnees : tout le dossier de données est alors
 * effacé une fois l'appli fermée.
 */
export const desinstaller = (effacerDonnees = false): Promise<BilanDesinstallation> =>
  invoke<BilanDesinstallation>('socle_desinstaller', { effacerDonnees });

/** Ferme l'appli ; si elle tourne depuis programme\, une copie de l'exe le supprime ensuite. */
export const fermerApresDesinstallation = (): Promise<void> => invoke<void>('socle_fermer_apres_desinstallation');

/** Une copie du dossier de sauvegardes. */
export interface Sauvegarde {
  nom: string;
  /** Le fichier d'où elle vient ; null si l'appli ne le sait pas (copie d'une ancienne version). */
  origine: string | null;
  taille: number;
}

/** Les sauvegardes, la plus récente d'abord. */
export const listerSauvegardes = (): Promise<Sauvegarde[]> => invoke<Sauvegarde[]>('socle_lister_sauvegardes');

/** Sauvegarde l'état actuel, puis remet la copie à sa place ; renvoie le fichier restauré. */
export const restaurerSauvegarde = (nom: string): Promise<string> => invoke<string>('socle_restaurer_sauvegarde', { nom });

/** Un champ qui diffère ; null : absent de ce côté. Les champs qui évoquent un secret sont masqués. */
export interface Difference {
  champ: string;
  avant: string | null;
  apres: string | null;
}

/** Ce qu'une restauration changerait : `avant` est l'état actuel, `apres` celui de la copie. */
export interface Comparaison {
  /** La copie et l'état actuel se lisent en JSON : la liste est complète. */
  json: boolean;
  differences: Difference[];
}

export const comparerSauvegarde = (nom: string): Promise<Comparaison> =>
  invoke<Comparaison>('socle_comparer_sauvegarde', { nom });

/** Ce que la reprise des données d'une ancienne version a fait. */
export interface BilanReprise {
  ancien: string;
  copie: string;
  repris: string[];
  nonRepris: string[];
}

export const bilanReprise = (): Promise<BilanReprise | null> => invoke<BilanReprise | null>('socle_bilan_reprise');

/** L'interface de la fenêtre principale est montée : sans cet appel, le cœur la dit vide au bout de 30 s. */
export const interfaceMontee = (): Promise<void> => invoke<void>('socle_interface_montee');

/** Une erreur JavaScript de l'interface, notée au journal (cinq au plus par lancement). */
export const erreurInterface = (message: string): Promise<void> => invoke<void>('socle_erreur_interface', { message });

/** La fenêtre principale est-elle affichée (ni cachée, ni réduite) ? Ensuite, l'événement « visibilite » le dit. */
export const fenetreAffichee = (): Promise<boolean> => invoke<boolean>('socle_fenetre_affichee');

/** Un reste de l'ancienne version (`Appli::ancienne_version`). */
export interface ResteAncien {
  genre: 'fichier' | 'dossier' | 'demarrage';
  /** Le chemin complet ; pour une entrée de démarrage, son nom. */
  chemin: string;
  /** Pour une entrée de démarrage, la commande qu'elle lance ; sinon vide. */
  detail: string;
  /** En octets, contenu compris ; 0 pour une entrée de démarrage. */
  taille: number;
}

/** Ce qui reste de l'ancienne version, et ce qui empêche de le ranger. */
export interface ApercuAncienneVersion {
  repriseFaite: boolean;
  restes: ResteAncien[];
  /** Les exes de l'ancienne version qui tournent encore : à fermer avant de ranger. */
  enCours: string[];
  /** Le rangement a déjà été proposé à l'ouverture de la fenêtre (une fois seulement). */
  proposee: boolean;
  /** Ce que l'appli veut dire avant le rangement (« l'ancienne version ne se lancera plus »), ou null. */
  avertissement?: string | null;
}

/** Ce que le rangement a fait. */
export interface RangementAncienneVersion {
  /** Le dossier où tout est rangé ; vide s'il n'y avait rien. */
  dossier: string;
  ranges: string[];
  nonRanges: string[];
}

/** Rien si l'appli ne déclare pas d'ancienne version. */
export const apercuAncienneVersion = (): Promise<ApercuAncienneVersion | null> =>
  invoke<ApercuAncienneVersion | null>('socle_apercu_ancienne_version');

/** Note que la fenêtre a proposé d'elle-même le rangement : elle ne le refera plus. */
export const ancienneVersionProposee = (): Promise<void> => invoke<void>('socle_ancienne_version_proposee');

/** Range les restes dans `sauvegardes\ancienne-version-<date>\` ; rien n'est supprimé. */
export const rangerAncienneVersion = (): Promise<RangementAncienneVersion> =>
  invoke<RangementAncienneVersion>('socle_ranger_ancienne_version');

/** Une tâche longue, telle que l'appli la décrit (événement « tache »). */
export interface Avancement {
  id: number;
  libelle: string;
  /** Entre 0 et 1 ; null tant que la durée est inconnue. */
  progression: number | null;
  detail: string;
  etape: 'en-cours' | 'finie' | 'annulee' | 'echec';
}

/** Demande l'annulation d'une tâche : elle s'arrête à son prochain pas. */
export const annulerTache = (id: number): Promise<boolean> => invoke<boolean>('socle_annuler_tache', { id });

/**
 * Événements envoyés par l'appli : « etat-icone » (le menu relit son état), « aller-a » (page ou dialogue à
 * montrer : « parametres », « mise-a-jour », ou une page de l'appli), « mise-a-jour » (version disponible), « tache » (une tâche longue
 * avance), « restauree » (un fichier a été restauré).
 */
// Module « Fichiers et dossiers » (fonction `fichiers` de la crate). Un chemin rendu ici est accordé : les commandes
// de l'appli peuvent le lire ou l'écrire (fenetre::fichiers::accorde).

/** Un filtre des fenêtres de Windows : un nom et ses extensions, sans point (`{ nom: 'Documents', extensions: ['md'] }`). */
export interface Filtre {
  nom: string;
  extensions: string[];
}

/** La fenêtre « Ouvrir » de Windows ; une liste vide si l'utilisateur annule. */
export const choisirFichiers = (options: { titre?: string; filtres?: Filtre[]; plusieurs?: boolean } = {}): Promise<string[]> =>
  invoke<string[]>('socle_choisir_fichiers', { options });

/** La fenêtre « Choisir un dossier » de Windows ; null si l'utilisateur annule. */
export const choisirDossier = (titre?: string): Promise<string | null> =>
  invoke<string | null>('socle_choisir_dossier', { titre: titre ?? null });

/** La fenêtre « Enregistrer sous » de Windows ; null si l'utilisateur annule. Rien n'est écrit ici. */
export const choisirEnregistrement = (
  options: { titre?: string; nomPropose?: string; filtres?: Filtre[] } = {},
): Promise<string | null> => invoke<string | null>('socle_choisir_enregistrement', { options });

/** Les fichiers passés à l'appli au lancement (double-clic dans l'Explorateur), une seule fois. */
export const fichiersOuverts = (): Promise<string[]> => invoke<string[]>('socle_fichiers_ouverts');

/** Un type de fichier que l'appli déclare, et son association. */
export interface EtatAssociation {
  extension: string;
  description: string;
  /** L'appli figure dans « Ouvrir avec » pour ce type. */
  associee: boolean;
  /** L'appli ouvre aussi ce type par un double-clic. */
  parDefaut: boolean;
}

export const lireAssociations = (): Promise<EtatAssociation[]> => invoke<EtatAssociation[]>('socle_lire_associations');

/** Associe ou dissocie un type déclaré ; renvoie l'état relu de tous les types. */
export const reglerAssociation = (extension: string, active: boolean): Promise<EtatAssociation[]> =>
  invoke<EtatAssociation[]>('socle_regler_association', { extension, active });

/** Un fichier de la liste des récents (`Appli::fichiers_recents`). */
export interface FichierRecent {
  chemin: string;
  /** Le nom du fichier seul. */
  nom: string;
  /** Faux si le fichier n'existe plus : montré grisé, il ne se rouvre pas. */
  existe: boolean;
}

/** Les fichiers récents, le plus récent d'abord ; null si l'appli n'en garde pas. */
export const lireRecents = (): Promise<FichierRecent[] | null> => invoke<FichierRecent[] | null>('socle_lire_recents');

/** Met un fichier que l'appli vient d'ouvrir en tête des récents ; il doit avoir été choisi par l'utilisateur. */
export const noterRecent = (chemin: string): Promise<void> => invoke<void>('socle_noter_recent', { chemin });

/** Rend un fichier de la liste de nouveau accessible, avant que l'appli le rouvre. */
export const rouvrirRecent = (chemin: string): Promise<void> => invoke<void>('socle_rouvrir_recent', { chemin });

/** Vide la liste des récents ; les fichiers eux-mêmes ne bougent pas. */
export const viderRecents = (): Promise<void> => invoke<void>('socle_vider_recents');

/** Les fichiers déposés sur la fenêtre (`fichiers-deposes`) ou ouverts depuis l'Explorateur appli ouverte (`fichiers-ouverts`). */
export const ecouterFichiers = (
  genre: 'fichiers-deposes' | 'fichiers-ouverts',
  rappel: (chemins: string[]) => void,
): Promise<UnlistenFn> => listen<string[]>(genre, (e) => rappel(e.payload));

/**
 * Une notification de Windows (module « notifications ») pour un événement que l'utilisateur doit voir alors qu'il
 * regarde ailleurs. Rend false sans rien montrer si le réglage est décoché ou si la fenêtre est devant.
 */
export const notifier = (titre: string, texte: string): Promise<boolean> =>
  invoke<boolean>('socle_notifier', { titre, texte });

/**
 * Ouvre une page dans le navigateur de l'utilisateur (module « liens ») : en HTTPS, vers un hôte que l'appli déclare
 * (`Appli::liens`). Une autre adresse est refusée avec la raison.
 */
export const ouvrirLien = (adresse: string): Promise<void> => invoke<void>('socle_ouvrir_lien', { adresse });

/** Un raccourci clavier global de l'appli (module « raccourcis »), tel que les Paramètres le montrent. */
export interface EtatRaccourci {
  id: string;
  description: string;
  /** La combinaison choisie (`Ctrl+Alt+K`) ; vide si le raccourci est coupé. */
  combinaison: string;
  /** Celle que l'appli propose ; vide si elle n'en propose pas. */
  parDefaut: string;
  /** Windows l'a accepté : il marche en ce moment. */
  actif: boolean;
  /** Pourquoi il ne marche pas (combinaison illisible, prise ailleurs, en double). */
  probleme: string | null;
}

export const lireRaccourcis = (): Promise<EtatRaccourci[]> => invoke<EtatRaccourci[]>('socle_lire_raccourcis');

/**
 * Change un raccourci (`Ctrl+Alt+K`), ou le coupe avec un texte vide. Rend l'état des raccourcis et les réglages tels
 * qu'écrits : l'appelant remplace sa copie des réglages.
 */
export const reglerRaccourci = (
  id: string,
  combinaison: string,
): Promise<{ raccourcis: EtatRaccourci[]; reglages: Reglages }> =>
  invoke<{ raccourcis: EtatRaccourci[]; reglages: Reglages }>('socle_regler_raccourci', { id, combinaison });

/** Une action demandée par une autre appli (module « echanges »), à accepter ou refuser. */
export interface DemandeAccord {
  numero: number;
  /** Le nom que l'appli appelante annonce ; rien ne le prouve. */
  appelant: string;
  description: string;
  /** La demande, en JSON lisible. */
  details: string;
}

/** Le service d'échanges de l'appli : son adresse s'il tourne, et ce qu'il propose (nom, description, genre). */
export interface EtatEchanges {
  adresse: string | null;
  proposes: [string, string, 'lecture' | 'action'][];
}

export const lireEchanges = (): Promise<EtatEchanges> => invoke<EtatEchanges>('socle_lire_echanges');

export const repondreEchange = (numero: number, accepte: boolean): Promise<void> =>
  invoke<void>('socle_repondre_echange', { numero, accepte });

export function ecouterEchanges(genre: 'echange-a-accepter', rappel: (d: DemandeAccord) => void): Promise<UnlistenFn>;
export function ecouterEchanges(genre: 'echange-traite', rappel: (numero: number) => void): Promise<UnlistenFn>;
export function ecouterEchanges(genre: string, rappel: (charge: never) => void): Promise<UnlistenFn> {
  return listen<never>(genre, (e) => rappel(e.payload));
}

export const ecouter = <T>(
  evenement: 'etat-icone' | 'aller-a' | 'mise-a-jour' | 'tache' | 'restauree' | 'raccourci' | 'visibilite',
  rappel: (charge: T) => void,
): Promise<UnlistenFn> =>
  listen<T>(evenement, (e) => rappel(e.payload));

/** Le message d'une erreur renvoyée par une commande Rust (du texte) ou par le navigateur. */
export function messageErreur(erreur: unknown): string {
  if (typeof erreur === 'string') return erreur;
  if (erreur instanceof Error) return erreur.message;
  return 'erreur inconnue';
}
