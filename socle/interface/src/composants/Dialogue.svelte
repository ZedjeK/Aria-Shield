<!--
  Une fenêtre de dialogue posée sur la page : voile sombre, cadre à coins coupés au liseré fin, titre en cyan, puis le
  contenu (À savoir, panneaux) et la rangée du bas (ligne d'état, boutons à droite, l'orange en dernier). La fenêtre
  n'est jamais accentuée : le liseré accentué va au panneau sur lequel agit le bouton orange. Échap la ferme.
  Elle s'ouvre en dialogue modal : la page derrière est inerte, et le focus revient d'où il venait à la fermeture.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    titre: string;
    fermer: () => void;
    children: Snippet;
    pied: Snippet;
  }

  let { titre, fermer, children, pied }: Props = $props();
  let voile = $state<HTMLDialogElement | null>(null);
  let cadre = $state<HTMLElement | null>(null);

  $effect(() => {
    const dialogue = voile;
    if (!dialogue) return;
    const origine = document.activeElement;
    // Modal : le navigateur rend inerte tout ce qui est derrière.
    dialogue.showModal();
    // Le cadre, pas le premier bouton : une touche Entrée restée enfoncée ne valide rien.
    cadre?.focus();
    const touche = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      // Le navigateur ne doit pas fermer de lui-même : c'est `fermer` qui décide (une action en cours la retient).
      e.preventDefault();
      fermer();
    };
    window.addEventListener('keydown', touche);
    return () => {
      window.removeEventListener('keydown', touche);
      dialogue.close();
      if (origine instanceof HTMLElement && origine.isConnected) origine.focus();
    };
  });
</script>

<dialog class="voile" aria-labelledby="titre-dialogue" bind:this={voile}>
  <div class="cadre" tabindex="-1" bind:this={cadre}>
    <div class="dedans">
      <h2 id="titre-dialogue">{titre}</h2>
      {@render children()}
      <div class="pied">{@render pied()}</div>
    </div>
  </div>
</dialog>

<style>
  /* Les styles que le navigateur pose sur un <dialog> sont défaits : le voile couvre toute la fenêtre. */
  .voile {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    max-width: none;
    max-height: none;
    margin: 0;
    border: 0;
    color: inherit;
    /* La colonne tient dans la fenêtre : un contenu trop long ne pousse plus le cadre hors de l'écran. */
    grid-template-columns: minmax(0, 1fr);
    place-items: center;
    padding: 24px;
    background: color-mix(in srgb, var(--fond) 72%, transparent);
  }

  .voile[open] {
    display: grid;
  }

  /* Le voile est le dialogue lui-même : le fond du navigateur ne s'y ajoute pas. */
  .voile::backdrop {
    background: transparent;
  }

  .cadre {
    --coins: polygon(
      var(--coupe) 0,
      100% 0,
      100% calc(100% - var(--coupe)),
      calc(100% - var(--coupe)) 100%,
      0 100%,
      0 var(--coupe)
    );
    width: min(620px, 100%);
    max-height: 100%;
    padding: 1px;
    clip-path: var(--coins);
    background: color-mix(in srgb, var(--cyan) 45%, transparent);
    outline: none;
  }

  .dedans {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-height: calc(100vh - 50px);
    overflow-y: auto;
    padding: 24px;
    clip-path: var(--coins);
    background: var(--fond);
  }

  h2 {
    margin: 0;
    color: var(--cyan);
    font-size: 20px;
    font-weight: 600;
  }

  .pied {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 12px;
  }
</style>
