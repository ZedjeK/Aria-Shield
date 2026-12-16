<!--
  Le menu latéral, opaque (le fond animé ne passe jamais dessous) : la marque (logo, ARIA, le nom de l'appli en
  orange), les familles de pages avec leur titre cyan et son filet, puis « Quitter » sous un filet, et en bas la
  version. Le logo sert aussi de poignée pour déplacer la fenêtre.

  Une appli peut y mettre son propre contenu (une liste de conversations, de documents) : il vient sous ses familles
  et défile seul, et la famille du socle (Journal, Paramètres) descend alors en bas, sans titre.
-->
<script lang="ts" generics="P extends string">
  import type { Snippet } from 'svelte';
  import Logo from './Logo.svelte';

  /** La cartouche du menu, la même pour toutes les applis (maquette d'Aria MD). */
  const TAILLE_LOGO = 64;

  interface Famille {
    titre: string;
    pages: { id: P; titre: string }[];
  }

  interface Props {
    /** Le logo de l'appli (voir Logo.svelte). */
    logo: string;
    nom: string;
    version: string;
    familles: Famille[];
    /** Une famille rangée en bas, sans titre (Journal, Paramètres quand l'appli a son contenu). */
    familleBas?: Famille | undefined;
    /** Le contenu propre à l'appli, sous ses familles, avec son propre défilement. */
    contenu?: Snippet | undefined;
    page: P;
    /** Appli en arrière-plan : la croix range dans l'icône, « Quitter » arrête vraiment. */
    quitter?: (() => void) | undefined;
  }

  let { logo, nom, version, familles, familleBas, contenu, page = $bindable(), quitter }: Props = $props();
</script>

<aside class="menu" class:avec-contenu={contenu !== undefined}>
  <!-- Le haut du menu prolonge la barre de titre : on y attrape la fenêtre, sur toute la hauteur du bloc. -->
  <div class="marque" data-tauri-drag-region="deep">
    <Logo {logo} taille={TAILLE_LOGO} />
    <div class="noms">
      <strong>Aria</strong>
      <span>{nom}</span>
    </div>
  </div>

  <nav aria-label="Pages">
    {#each familles as famille (famille.titre)}
      <p class="famille">{famille.titre}</p>
      {#each famille.pages as entree (entree.id)}
        <button
          type="button"
          class="entree"
          class:active={entree.id === page}
          aria-current={entree.id === page ? 'page' : undefined}
          onclick={() => (page = entree.id)}>{entree.titre}</button
        >
      {/each}
    {/each}
  </nav>

  {#if contenu}
    <div class="contenu">{@render contenu()}</div>
  {/if}

  {#if familleBas}
    <nav class="bas" aria-label="Pages de l'appli">
      {#each familleBas.pages as entree (entree.id)}
        <button
          type="button"
          class="entree"
          class:active={entree.id === page}
          aria-current={entree.id === page ? 'page' : undefined}
          onclick={() => (page = entree.id)}>{entree.titre}</button
        >
      {/each}
    </nav>
  {/if}

  {#if quitter}
    <div class="zone-quitter">
      <button type="button" class="quitter" onclick={quitter}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3v9" /><path d="M6.3 6.8a8 8 0 1 0 11.4 0" /></svg>
        Quitter
      </button>
    </div>
  {/if}

  <div class="pied code">
    <span>v{version}</span>
    <span>tout en local</span>
  </div>
</aside>

<style>
  .menu {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow-y: auto;
    padding: 0 0 16px;
    background: var(--panneau);
    border-right: 1px solid var(--ligne);
  }

  /* Avec un contenu d'appli, seul ce contenu défile, le reste reste en place ; il garde une hauteur utile, et c'est
     alors tout le menu qui défile si la fenêtre est trop basse. */
  .contenu {
    flex: 1 0 140px;
    min-height: 140px;
    margin-top: 12px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--ligne) transparent;
  }

  .bas {
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--ligne);
  }

  .marque {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 20px 18px 10px;
  }

  .noms {
    display: flex;
    flex-direction: column;
    /* Un nom long passe à la ligne plutôt que de sortir du menu. */
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .noms strong {
    color: #fff;
    font-size: 30px;
    font-weight: 700;
    letter-spacing: 0.08em;
    line-height: 1.1;
    text-transform: uppercase;
    text-shadow: 0 0 14px color-mix(in srgb, var(--cyan) 60%, transparent);
  }

  .noms span {
    color: var(--orange);
    font-family: var(--police-code);
    font-size: 14px;
    font-weight: 700;
    letter-spacing: 0.2em;
    text-transform: uppercase;
  }

  nav {
    display: flex;
    flex-direction: column;
  }

  .famille {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0;
    padding: 22px 20px 8px;
    color: var(--cyan);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.2em;
    text-transform: uppercase;
  }

  .famille::after {
    content: '';
    flex: 1;
    height: 1px;
    background: var(--ligne);
  }

  .entree {
    height: 42px;
    padding: 0 20px;
    border: 0;
    border-left: 3px solid transparent;
    background: none;
    color: var(--texte-2);
    font: 600 12.5px var(--police);
    letter-spacing: 0.12em;
    text-align: left;
    text-transform: uppercase;
    cursor: pointer;
  }

  .entree:hover,
  .entree:focus-visible {
    color: var(--texte);
    outline: none;
  }

  .entree:focus-visible {
    box-shadow: inset 0 0 0 1px var(--cyan);
  }

  .entree.active {
    border-left-color: var(--cyan);
    background: color-mix(in srgb, var(--cyan) 7%, transparent);
    color: var(--cyan);
  }

  .zone-quitter {
    margin: 16px 20px 0;
    padding-top: 14px;
    border-top: 1px solid var(--ligne);
  }

  .quitter {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 0;
    border: 0;
    background: none;
    color: var(--rouge);
    font: 600 12px var(--police);
    letter-spacing: 0.12em;
    text-transform: uppercase;
    cursor: pointer;
  }

  .quitter svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.2;
    stroke-linecap: round;
  }

  .pied {
    display: flex;
    flex-direction: column;
    margin-top: auto;
    padding: 16px 20px 0;
    color: var(--texte-2);
    font-size: 11px;
  }

  .pied span {
    color: inherit;
    font-weight: 400;
    letter-spacing: normal;
    text-transform: none;
  }

  /* Fenêtre basse : le menu se resserre pour laisser sa place au contenu de l'appli. */
  @media (max-height: 720px) {
    .avec-contenu .marque {
      padding: 10px 18px 4px;
    }

    .avec-contenu .famille {
      padding: 10px 20px 4px;
    }

    .avec-contenu .entree {
      height: 34px;
    }

    .avec-contenu .zone-quitter {
      margin-top: 0;
      padding-top: 4px;
    }
  }
</style>
