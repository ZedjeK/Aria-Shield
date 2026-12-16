<!--
  La fenêtre principale d'une appli Aria : menu latéral à gauche (marque, familles de pages, Quitter, version), et à
  droite la zone des pages sur son décor (nuit profonde, grille fine, halos, fond animé) : barre de titre avec le
  chemin et l'état en direct, bandeau de mise à jour, la page, puis la ligne d'état. L'appli donne son logo, ses
  familles de pages, ses pastilles, le contenu de ses pages et le motif de son fond animé ; le Journal et les
  Paramètres viennent du socle. Une appli peut aussi remplir le menu latéral (`menu`) : il s'élargit alors à 256 px, et
  le Journal et les Paramètres descendent en bas, sans titre de famille.
-->
<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import {
    ancienneVersionProposee,
    apercuAncienneVersion,
    ecouter,
    enregistrerReglages,
    erreurInterface,
    interfaceMontee,
    identite as lireIdentite,
    lireReglages,
    messageErreur,
    miseAJourDisponible,
    quitter,
    type ApercuAncienneVersion,
    type Identite,
    type InfosMiseAJour,
    type Reglages,
  } from './api';
  import { aProposer } from './ancienne';
  import {
    pageDeDepart,
    pageExiste,
    pageLarge,
    pagePleine,
    pagePleineHauteur,
    pageSerree,
    pageSeule,
    type Famille,
    type Outils,
    type ReglagesAppli,
  } from './fenetre';
  import type { MotifFond } from './fond';
  import type { Pastille } from './menu';
  import Bandeau from './composants/Bandeau.svelte';
  import BarreTitre from './composants/BarreTitre.svelte';
  import Bouton from './composants/Bouton.svelte';
  import EtatDirect from './composants/EtatDirect.svelte';
  import FondAnime from './composants/FondAnime.svelte';
  import MenuLateral from './composants/MenuLateral.svelte';
  import DialogueAssistant from './dialogues/Assistant.svelte';
  import DemandeEchange from './dialogues/DemandeEchange.svelte';
  import DialogueMiseAJour from './dialogues/MiseAJour.svelte';
  import DialogueRangerAncienne from './dialogues/RangerAncienne.svelte';
  import { suivreTaches, taches, tachesEnCours } from './taches.svelte';
  import Journal from './pages/Journal.svelte';
  import Parametres from './pages/Parametres.svelte';

  interface Props {
    /** Le logo de l'appli : `import logo from './logo.svg'`. */
    logo: string;
    /** Les familles des pages du travail de l'appli ; la famille « Appli » (Journal, Paramètres) vient du socle. */
    familles: Famille[];
    /** Les pastilles d'état de l'appli, avant celle des mises à jour, qui vient du socle. */
    pastilles?: Pastille[];
    /** La page de l'appli à montrer, d'après son identifiant. */
    contenu: Snippet<[string, Outils]>;
    /**
     * Le motif du fond animé, qui dit ce que fait l'appli : il dessine un élément à un instant donné (voir
     * `MotifFond`). Sans lui, des points traversent la zone. Les règles du fond restent celles du socle.
     */
    motif?: MotifFond;
    /**
     * Le contenu propre à l'appli dans le menu latéral, sous ses familles, avec son propre défilement (une liste de
     * conversations, de documents). Il reçoit la page en cours et les outils : `outils.ouvrir(page)` ouvre la page
     * de travail. Sans lui, le menu reste celui des autres applis.
     */
    menu?: Snippet<[string, Outils]> | undefined;
    /**
     * Une appli qui n'a qu'une page de travail peut la cacher du menu latéral : `retour` est alors le texte du bouton
     * qui y ramène depuis le Journal et les Paramètres (« Retour à l'éditeur »). Sans effet si l'appli a plusieurs
     * pages.
     */
    retour?: string | undefined;
    /**
     * Les panneaux de réglages propres à l'appli, posés dans la page Paramètres avant « Assistant ». Leurs valeurs
     * vivent sous la clé `appli` de `reglages.json` (voir `ReglagesAppli`).
     */
    parametres?: Snippet<[ReglagesAppli]> | undefined;
    /** La page montrée à l'ouverture ; sans elle, ou si elle n'existe pas, la première des familles de l'appli. */
    accueil?: string | undefined;
    /**
     * L'appli a son propre assistant de premier lancement : le socle n'ouvre pas le sien, et « Revoir l'assistant »,
     * dans les Paramètres, appelle cette fonction. L'appli ouvre elle-même le sien au premier lancement, et pose
     * `assistantVu` quand il est terminé.
     */
    ouvrirAssistant?: (() => void) | undefined;
  }

  let { logo, familles, pastilles = [], contenu, motif, menu, retour, parametres, accueil, ouvrirAssistant }: Props =
    $props();

  /** Les pages de l'appli elle-même, à part du travail de l'appli. */
  const familleAppli: Famille = {
    titre: 'Appli',
    pages: [
      { id: 'journal', titre: 'Journal' },
      { id: 'parametres', titre: 'Paramètres' },
    ],
  };
  const toutes = $derived([...familles, familleAppli]);
  /** La page de travail cachée du menu : seulement si l'appli n'en a qu'une et donne le texte du retour. */
  const cachee = $derived(retour ? pageSeule(familles) : null);
  /** Les familles montrées en haut du menu latéral. */
  const montrees = $derived(cachee ? (menu ? [] : [familleAppli]) : menu ? familles : toutes);

  let identite = $state<Identite | null>(null);
  let reglages = $state<Reglages | null>(null);
  // svelte-ignore state_referenced_locally
  let page = $state<string>(pageDeDepart(familles, accueil));
  /** La zone qui défile : la même pour toutes les pages. */
  let zonePage = $state<HTMLElement | null>(null);
  let miseAJour = $state<InfosMiseAJour | null>(null);
  let bandeauRange = $state(false);
  let dialogueMiseAJour = $state(false);
  let assistant = $state(false);
  /** Ce que l'ancienne version a laissé, proposé au rangement une fois à l'ouverture (voir `aProposer`). */
  let ancienneAProposer = $state<ApercuAncienneVersion | null>(null);
  let etat = $state('');
  let erreur = $state(false);

  const nomCourt = $derived(identite?.nom.replace(/^Aria\s+/, '') ?? '');
  const famille = $derived(toutes.find((f) => f.pages.some((p) => p.id === page)));
  const titrePage = $derived(famille?.pages.find((p) => p.id === page)?.titre ?? '');
  const large = $derived(pageLarge(toutes, page));
  const pleine = $derived(pagePleine(toutes, page));
  const pleineHauteur = $derived(pagePleineHauteur(toutes, page));
  const serree = $derived(pageSerree(toutes, page));
  const toutesPastilles: Pastille[] = $derived([
    ...pastilles,
    // Une tâche longue en cours : pastille cyan tant qu'elle tourne.
    ...tachesEnCours(taches).map(
      (t): Pastille => ({
        nom: t.libelle,
        detail: t.progression === null ? t.detail || 'en cours' : `${Math.round(t.progression * 100)} %`,
        ton: 'actif',
      }),
    ),
    {
      nom: 'Mises à jour',
      detail: miseAJour
        ? `${miseAJour.version} disponible`
        : reglages?.chercherMisesAJour === false
          ? 'désactivées'
          : 'aucune connue',
      ton: miseAJour ? 'information' : 'repos',
    },
  ]);

  function signaler(texte: string, estErreur = false) {
    etat = texte;
    erreur = estErreur;
  }

  /** Change de page : elle s'ouvre en haut, et le message de la ligne d'état reste à celle où il a été donné. */
  function changerPage(id: string) {
    if (id === page) return;
    page = id;
    zonePage?.scrollTo(0, 0);
    signaler('');
  }

  /** Ouvre une page du menu, comme un clic dans le menu latéral ; rien si elle n'existe pas. */
  function ouvrir(id: string): boolean {
    if (!pageExiste(toutes, id)) return false;
    changerPage(id);
    return true;
  }

  const outils: Outils = {
    get identite() {
      return identite;
    },
    get reglages() {
      return reglages;
    },
    signaler,
    ouvrir,
  };

  /** Ce que reçoivent les réglages de l'appli : leur clé dans `reglages.appli`, puis l'enregistrement. */
  const reglagesAppli: ReglagesAppli = {
    lire: (cle) => reglages?.appli[cle],
    ecrire: (cle, valeur) => {
      if (!reglages) return;
      reglages.appli[cle] = valeur;
      void enregistrer();
    },
    signaler,
  };

  onMount(() => {
    // L'interface est là : le cœur cesse de surveiller une fenêtre vide. Ses erreurs ensuite vont au journal.
    void interfaceMontee().catch(() => {});
    const surErreur = (e: ErrorEvent) => {
      void erreurInterface(`${e.message} (${e.filename}:${e.lineno})`).catch(() => {});
    };
    const surRejet = (e: PromiseRejectionEvent) => {
      void erreurInterface(`promesse rejetée : ${messageErreur(e.reason)}`).catch(() => {});
    };
    window.addEventListener('error', surErreur);
    window.addEventListener('unhandledrejection', surRejet);
    void (async () => {
      try {
        [identite, reglages] = await Promise.all([lireIdentite(), lireReglages()]);
        lus = $state.snapshot(reglages);
        // Premier lancement : l'assistant présente l'appli et règle l'essentiel.
        if (!reglages.assistantVu && !ouvrirAssistant) assistant = true;
        miseAJour ??= await miseAJourDisponible();
        // Après une refonte : ce que l'ancienne version a laissé (son exe, son entrée de démarrage) est proposé au
        // rangement, une seule fois, et pas par-dessus l'assistant : ce sera alors au lancement suivant.
        const ancienne = await apercuAncienneVersion();
        const assistantDeLAppli = ouvrirAssistant !== undefined && !reglages.assistantVu;
        if (aProposer(ancienne) && !assistant && !assistantDeLAppli && !dialogueMiseAJour) {
          ancienneAProposer = ancienne;
          void ancienneVersionProposee().catch((e: unknown) => signaler(messageErreur(e), true));
        }
      } catch (e) {
        signaler(`Démarrage incomplet : ${messageErreur(e)}`, true);
      }
    })();
    // « Paramètres », « Voir la mise à jour » et les pages de l'appli dans le menu de l'icône.
    const arretAllerA = ecouter<string>('aller-a', (cible) => {
      if (cible === 'parametres') changerPage('parametres');
      else if (cible === 'mise-a-jour') {
        if (miseAJour) dialogueMiseAJour = true;
      } else if (!ouvrir(cible)) signaler(`Page introuvable : ${cible}`, true);
    });
    suivreTaches();
    // Une sauvegarde restaurée a pu remettre les réglages : ils sont relus.
    const arretRestauree = ecouter<string>('restauree', () => {
      void lireReglages().then((frais) => {
        reglages = frais;
        lus = frais;
      });
    });
    // Une version plus récente trouvée au lancement (la recherche ne bloque pas l'appli).
    const arretMiseAJour = ecouter<string>('mise-a-jour', () => {
      // Une version annoncée remontre le bandeau, même rangé par « Plus tard » : c'est lui qui mène à l'installation.
      bandeauRange = false;
      void miseAJourDisponible().then((infos) => (miseAJour = infos));
    });
    return () => {
      window.removeEventListener('error', surErreur);
      window.removeEventListener('unhandledrejection', surRejet);
      void arretAllerA.then((f) => f());
      void arretMiseAJour.then((f) => f());
      void arretRestauree.then((f) => f());
    };
  });

  /**
   * Les réglages tels que la fenêtre les a lus ou envoyés : l'enregistrement n'écrit que ce qui a changé depuis, et
   * garde ce que l'appli a écrit de son côté.
   */
  let lus: Reglages | undefined;

  async function enregistrer() {
    if (!reglages) return;
    const envoyes = $state.snapshot(reglages);
    const avant = lus;
    // Tout de suite : un second enregistrement parti avant la réponse part de ceux-ci.
    lus = envoyes;
    try {
      reglages = await enregistrerReglages(envoyes, avant);
      lus = $state.snapshot(reglages);
      signaler('Réglages enregistrés.');
    } catch (e) {
      lus = avant;
      signaler(messageErreur(e), true);
    }
  }
</script>

{#snippet menuAppli()}
  {#if menu}{@render menu(page, outils)}{/if}
{/snippet}

{#snippet panneauxAppli()}
  {#if parametres}{@render parametres(reglagesAppli)}{/if}
{/snippet}

<div class="fenetre" class:menu-large={menu !== undefined}>
  <MenuLateral
    {logo}
    nom={nomCourt}
    version={identite?.version ?? ''}
    familles={montrees}
    familleBas={menu ? familleAppli : undefined}
    contenu={menu ? menuAppli : undefined}
    bind:page={() => page, changerPage}
    quitter={identite?.enFond ? () => void quitter() : undefined}
  />

  <main class="zone">
    <!-- Décor : nuit profonde, grille fine, halo bleu au centre, halo orange en bas à droite. -->
    <div class="decor" aria-hidden="true"></div>
    {#if reglages}
      <FondAnime reglages={reglages.fond} {motif} />
    {/if}

    <BarreTitre>
      <span class="chemin">{famille?.titre ?? ''} <b>/ {titrePage}</b></span>
      <EtatDirect pastilles={toutesPastilles} />
    </BarreTitre>

    {#if miseAJour && !bandeauRange}
      <Bandeau
        etiquette="Mise à jour disponible"
        texte={`La version ${miseAJour.version} est publiée (en cours : ${miseAJour.actuelle}).`}
      >
        <Bouton genre="discret" petit onclick={() => (bandeauRange = true)}>Plus tard</Bouton>
        <Bouton petit onclick={() => (dialogueMiseAJour = true)}>Voir</Bouton>
      </Bandeau>
    {/if}

    <div
      class="page"
      class:large
      class:pleine
      class:pleine-hauteur={pleineHauteur}
      class:serree
      bind:this={zonePage}
    >
      {#if cachee && retour && (page === 'journal' || page === 'parametres')}
        <div class="retour">
          <Bouton genre="discret" petit onclick={() => ouvrir(cachee.id)}>{retour}</Bouton>
        </div>
      {/if}
      {#if page === 'journal'}
        <Journal {signaler} />
      {:else if page === 'parametres'}
        {#if identite && reglages}
          <Parametres
            {identite}
            bind:reglages
            {enregistrer}
            {signaler}
            ouvrirAssistant={ouvrirAssistant ?? (() => (assistant = true))}
            appli={parametres ? panneauxAppli : undefined}
          />
        {/if}
      {:else}
        {@render contenu(page, outils)}
      {/if}

      <p class="etat" class:erreur class:message={etat !== ''} role="status">{etat}</p>
    </div>
  </main>
</div>

{#if assistant && identite && reglages}
  <DialogueAssistant {identite} bind:reglages {enregistrer} {signaler} fermer={() => (assistant = false)} />
{/if}

{#if identite?.modules.includes('echanges')}
  <DemandeEchange />
{/if}

{#if dialogueMiseAJour && miseAJour}
  <DialogueMiseAJour infos={miseAJour} fermer={() => (dialogueMiseAJour = false)} />
{/if}

{#if ancienneAProposer}
  <DialogueRangerAncienne apercu={ancienneAProposer} fermer={() => (ancienneAProposer = null)} />
{/if}

<style>
  .fenetre {
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr);
    height: 100%;
  }

  /* Un menu qui porte le contenu de l'appli : un peu plus large. */
  .fenetre.menu-large {
    grid-template-columns: 256px minmax(0, 1fr);
  }

  .zone {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
    overflow: hidden;
    background: linear-gradient(180deg, var(--fond) 0%, #061026 55%, var(--fond) 100%);
  }

  .decor {
    position: absolute;
    inset: 0;
    pointer-events: none;
    background:
      radial-gradient(ellipse 550px 450px at 50% 50%, rgb(92 139 255 / 18%), transparent 70%),
      radial-gradient(ellipse 450px 350px at 100% 100%, rgb(255 138 31 / 9%), transparent 70%),
      linear-gradient(rgb(125 249 255 / 6%) 1px, transparent 1px) 0 0 / 40px 40px,
      linear-gradient(90deg, rgb(125 249 255 / 6%) 1px, transparent 1px) 0 0 / 40px 40px;
  }

  /* Le chemin garde une place : quand elle manque, ce sont les pastilles qui se resserrent. */
  .chemin {
    flex: 1 1 0;
    min-width: 96px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--texte-2);
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.16em;
    text-transform: uppercase;
  }

  .chemin b {
    color: var(--cyan);
    font-weight: 500;
  }

  .page {
    position: relative;
    z-index: 1;
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 16px;
    width: 100%;
    max-width: 1100px;
    margin: 0 auto;
    overflow-y: auto;
    padding: 18px 28px 28px;
  }

  /* Une page de travail déclarée large : plus de place, sans s'étirer sans fin sur un très grand écran. */
  .page.large {
    max-width: 1760px;
  }

  /* Le retour vers la page de travail cachée du menu, en haut du Journal et des Paramètres. */
  .retour {
    display: flex;
  }

  /* Une page déclarée pleine : toute la largeur de la zone, même sur un très grand écran. */
  .page.pleine {
    max-width: none;
  }

  /* Une page qui remplit la hauteur : un Panneau ou une ZoneDepot « etire » prend la place qui reste. Elle ne défile
     que si la fenêtre est trop basse pour leur hauteur plancher. */
  .page.pleine-hauteur {
    min-height: 0;
  }

  /* Une page déclarée serrée : des marges et des écarts réduits, la place va au contenu. */
  .page.serree {
    gap: 10px;
    padding: 10px 16px 12px;
  }

  .page :global(h1) {
    margin: 0;
    font-size: 26px;
    font-weight: 600;
    letter-spacing: 0.02em;
  }

  .page :global(.sous-titre) {
    margin: -10px 0 0;
    color: var(--texte-2);
  }

  .page :global(.discret) {
    color: var(--texte-2);
  }

  /* Sans ce refus de rétrécir, une page qui défile tasse le message à une ligne et le reste sort de son cadre. */
  .etat {
    flex-shrink: 0;
    min-height: 1.5em;
    margin: auto 0 0;
    color: var(--texte-2);
  }

  .etat.erreur {
    color: var(--rouge);
  }

  /* Un message se lit là où l'on agit : page qui défile, il reste en bas de la zone, par-dessus le contenu. Son cadre
     est une ombre, pour que la page ne bouge pas quand il paraît. */
  .etat.message {
    position: sticky;
    bottom: 0;
    z-index: 2;
    background: var(--fond);
    box-shadow:
      0 0 0 8px var(--fond),
      0 0 0 9px var(--ligne);
  }

  .etat.message.erreur {
    box-shadow:
      0 0 0 8px var(--fond),
      0 0 0 9px var(--rouge);
  }
</style>
