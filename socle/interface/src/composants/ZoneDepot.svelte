<!--
  Une zone où déposer des fichiers (module « Fichiers et dossiers »). Pendant le glisser, un cadre cyan pointillé dit
  qu'on peut lâcher ; au dépôt, `deposer` reçoit les chemins, déjà accordés aux commandes de l'appli. Une seule zone
  par page : Windows dépose sur toute la fenêtre. « etire » : la zone prend toute la hauteur qui reste (page pleine
  hauteur) et la donne à son contenu.
-->
<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { ecouterFichiers } from '../api';

  interface Props {
    /** Ce que dit la zone pendant le glisser (« Dépose tes notes ici »). */
    texte: string;
    deposer: (chemins: string[]) => void;
    /** Prend toute la hauteur qui reste dans son parent, et la donne à son contenu. */
    etire?: boolean;
    children?: Snippet;
  }

  let { texte, deposer, etire = false, children }: Props = $props();
  let survol = $state(false);

  onMount(() => {
    const fins: Array<() => void> = [];
    void ecouterFichiers('fichiers-deposes', (chemins) => {
      survol = false;
      if (chemins.length > 0) deposer(chemins);
    }).then((fin) => fins.push(fin));
    void getCurrentWebview()
      .onDragDropEvent((e) => {
        if (e.payload.type === 'enter' || e.payload.type === 'over') survol = true;
        else if (e.payload.type === 'leave') survol = false;
      })
      .then((fin) => fins.push(fin));
    return () => fins.forEach((fin) => fin());
  });
</script>

<div class="zone" class:survol class:etire>
  {@render children?.()}
  {#if survol}
    <div class="voile" aria-live="polite">{texte}</div>
  {/if}
</div>

<style>
  /* Son contenu s'espace comme celui de la page. */
  .zone {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  /* Une hauteur plancher, comme un Panneau étiré : fenêtre basse, c'est la page qui défile. */
  .zone.etire {
    flex: 1;
    min-height: 280px;
  }

  .zone.etire > :global(*:not(.voile, h1, .sous-titre)) {
    flex: 1;
    min-height: 0;
  }

  .voile {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    border: 2px dashed var(--cyan);
    background: color-mix(in srgb, var(--fond) 82%, transparent);
    color: var(--cyan);
    font-weight: 600;
    pointer-events: none;
  }
</style>
