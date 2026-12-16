// Banc de rendu : simule les réponses de Tauri, puis monte l'appli d'essai. Les données ressemblent à celles d'une
// vraie appli, longues de préférence : c'est ce qui casse une mise en page.
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { demarrer } from '../src/demarrer';
import App from './App.svelte';

mockWindows('principale');

// Un chemin long et sans tiret : il doit passer à la ligne partout où il se montre.
const DOSSIER = 'C:\\Users\\essai\\Desktop\\UnDossierAuNomVraimentTresLongSansAucunTiret\\.Aria-Essai';

const reglages = {
  format: 2,
  fond: { actif: true, vitesse: 'normale', minimum: 6, maximum: 14 },
  chercherMisesAJour: true,
  assistantVu: true,
  notifications: true,
  raccourcis: {},
  fichiersRecents: 20,
  appli: {},
};

const reponses: Record<string, unknown> = {
  socle_identite: {
    nom: 'Aria Essai',
    version: '0.1.0',
    promesse: "Vérifie ce que fait le socle, de l'installation aux mises à jour.",
    enFond: true,
    programme: 'C:\\Users\\exemple\\.Aria-Essai\\programme',
    dossier: DOSSIER,
    modules: ['fichiers', 'notifications', 'raccourcis', 'droits', 'echanges'],
    garder: [{ nom: 'models', pourquoi: 'les modèles de la version 0.27, 26 Go' }],
  },
  socle_gardes: { garder: [{ nom: 'models', pourquoi: 'les modèles de la version 0.27, 26 Go' }], refus: null },
  socle_lire_reglages: reglages,
  socle_enregistrer_reglages: reglages,
  socle_chercher_mise_a_jour: null,
  socle_mise_a_jour_disponible: { nom: 'Aria Essai', actuelle: '0.1.0', version: '0.2.0', taille: 18_400_000 },
  socle_lire_journal: Array.from({ length: 12 }, (_, i) => ({
    date: '2026-11-29T18:07:09+01:00',
    type: ['réglages', 'sauvegarde', 'mise à jour', 'échanges'][i % 4],
    bilan:
      i % 3 === 0
        ? 'fond.vitesse : normale → rapide ; fond.maximum : 12 → 14 ; une ligne assez longue pour se replier dans sa colonne'
        : 'service sur 127.0.0.1:8500, annoncé dans le dossier commun',
  })),
  socle_lire_recents: [
    { chemin: 'C:\\Users\\zeman\\Documents\\Notes\\journal de bord.md', nom: 'journal de bord.md', existe: true },
    {
      chemin: 'C:\\Users\\zeman\\Documents\\Projets\\un dossier au nom assez long pour être coupé\\idées.md',
      nom: 'idées.md',
      existe: true,
    },
    { chemin: 'D:\\Clé USB\\ancien.md', nom: 'ancien.md', existe: false },
  ],
  socle_lister_sauvegardes: [
    { nom: '2026-11-29_07-30-12_1.json', origine: `${DOSSIER}\\conversations\\1.json`, taille: 8_120 },
    { nom: '2026-11-28_19-02-44_reglages.json', origine: `${DOSSIER}\\reglages.json`, taille: 812 },
    { nom: '2026-11-20_10-00-00_ancien.json', origine: null, taille: 96 },
  ],
  socle_comparer_sauvegarde: {
    json: true,
    differences: [
      { champ: 'format', avant: null, apres: '1' },
      {
        champ: 'messages',
        avant: null,
        apres: JSON.stringify(
          Array.from({ length: 30 }, (_, i) => ({ role: i % 2 ? 'assistant' : 'user', contenu: `Message ${i + 1}` })),
        ),
      },
    ],
  },
  socle_lire_demarrage_auto: false,
  socle_lire_associations: [
    { extension: 'md', description: 'Document Markdown', associee: true, parDefaut: false },
    { extension: 'jdr', description: 'Partie de jeu de rôle', associee: false, parDefaut: false },
  ],
  socle_lire_raccourcis: [
    {
      id: 'capturer',
      description: "Capturer l'écran",
      combinaison: 'Ctrl+Alt+Maj+K',
      parDefaut: 'Ctrl+Alt+K',
      actif: true,
      probleme: null,
    },
    {
      id: 'noter',
      description: 'Noter une idée sans ouvrir la fenêtre',
      combinaison: '',
      parDefaut: 'Ctrl+Maj+N',
      actif: false,
      probleme: 'déjà pris par un autre programme',
    },
  ],
  socle_lire_echanges: {
    adresse: '127.0.0.1:8500',
    proposes: [
      ['lire-note', 'Lire une note', 'lecture'],
      ['ajouter-note', 'Ajouter une note', 'action'],
    ],
  },
  socle_fichiers_ouverts: [],
  // Le panneau « Ancienne version » des Paramètres, avec un chemin long qui doit se replier.
  socle_apercu_ancienne_version: {
    repriseFaite: true,
    restes: [
      { genre: 'fichier', chemin: 'C:\\Users\\zeman\\.Aria-Essai\\Aria-Essai.exe', detail: '', taille: 68_933_632 },
      { genre: 'dossier', chemin: 'C:\\Users\\zeman\\AppData\\Local\\AriaEssai', detail: '', taille: 246_000_000 },
      { genre: 'demarrage', chemin: 'AriaEssai', detail: '"C:\\Ancien\\AriaEssai.exe" -tray', taille: 0 },
    ],
    enCours: [],
    // Déjà proposée : le banc montre les pages, sans le dialogue posé dessus à l'ouverture.
    proposee: true,
    avertissement: "L'ancienne version ne se lancera plus une fois rangée.",
  },
};

// Une recherche hors ligne : un message d'erreur assez long pour passer à la ligne, même sur un grand écran.
const horsLigne =
  'recherche impossible : Aucune connexion n’a pu être établie car l’ordinateur cible l’a expressément refusée. ' +
  '(os error 10061). Vérifie ta connexion, ton pare-feu et ton mandataire, puis recommence dans quelques minutes.';

// Comme le cœur, l'enregistrement rend les réglages reçus : les réglages de l'appli gardent leur valeur à l'écran.
mockIPC(
  (commande, args) => {
    if (commande === 'socle_chercher_mise_a_jour') return Promise.reject(horsLigne);
    return commande === 'socle_enregistrer_reglages' && args && 'reglages' in args
      ? args.reglages
      : (reponses[commande] ?? null);
  },
  { shouldMockEvents: true },
);

// Comme une vraie appli : polices, thème, puis la vue de la fenêtre « principale ».
demarrer(App);
