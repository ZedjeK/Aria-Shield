<!--
  Un bouton qui ouvre une courte liste de choix sous lui (un seul bouton « Exporter » pour plusieurs formats, un
  dossier parmi les récents). Forme du bouton en biais, contour cyan ; la liste est un panneau au liseré fin.

  Au clavier, comme un menu de Windows : Entrée, Espace ou Flèche bas ouvrent sur le premier choix, Flèche haut sur le
  dernier ; les flèches, Début et Fin s'y déplacent en sautant les choix grisés ; Entrée choisit ; Échap ferme et rend
  le focus au bouton ; Tab ou un clic ailleurs ferment.
-->
<script lang="ts" generics="T extends string">
  import { tick } from 'svelte';
  import { choixVoisin, type ChoixMenu } from '../deroulant';

  interface Props {
    /** Le texte du bouton, en casse normale (« Exporter »). */
    libelle: string;
    choix: ChoixMenu<T>[];
    /** Appelé avec l'identifiant du choix ; le menu est déjà fermé. */
    surChoix: (id: T) => void;
    /** Plus bas et plus étroit, comme `Bouton petit`. */
    petit?: boolean;
    desactive?: boolean;
  }

  let { libelle, choix, surChoix, petit = false, desactive = false }: Props = $props();

  const id = $props.id();
  let ouvert = $state(false);
  let declencheur = $state<HTMLButtonElement | null>(null);
  let racine = $state<HTMLElement | null>(null);
  let liste = $state<HTMLElement | null>(null);
  let lignes = $state<(HTMLButtonElement | null)[]>([]);
  /** La place de la liste, sous le bouton, en pixels de la fenêtre. */
  let place = $state({ haut: 0, gauche: 0, largeur: 0 });

  async function ouvrir(sens: 'premier' | 'dernier') {
    const cadre = declencheur?.getBoundingClientRect();
    if (cadre) place = { haut: cadre.bottom + 6, gauche: cadre.left, largeur: cadre.width };
    ouvert = true;
    await tick();
    // Dans la couche du dessus : ni le cadre à coins coupés d'un panneau ni un défilement ne la rognent.
    liste?.showPopover();
    lignes[choixVoisin(choix, -1, sens)]?.focus({ preventScroll: true });
  }

  function fermer(rendreLeFocus: boolean) {
    ouvert = false;
    if (rendreLeFocus) declencheur?.focus();
  }

  // La liste est placée une fois, à l'ouverture : un défilement ou un changement de taille la ferme.
  $effect(() => {
    if (!ouvert) return;
    const surDeplacement = () => fermer(false);
    document.addEventListener('scroll', surDeplacement, true);
    window.addEventListener('resize', surDeplacement);
    return () => {
      document.removeEventListener('scroll', surDeplacement, true);
      window.removeEventListener('resize', surDeplacement);
    };
  });

  function choisir(element: ChoixMenu<T>) {
    if (element.desactive === true) return;
    fermer(true);
    surChoix(element.id);
  }

  function toucheDeclencheur(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      void ouvrir('premier');
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      void ouvrir('dernier');
    }
  }

  function toucheListe(e: KeyboardEvent) {
    const courant = lignes.findIndex((l) => l === document.activeElement);
    let cible = -1;
    if (e.key === 'ArrowDown') cible = choixVoisin(choix, courant, 1);
    else if (e.key === 'ArrowUp') cible = choixVoisin(choix, courant, -1);
    else if (e.key === 'Home') cible = choixVoisin(choix, courant, 'premier');
    else if (e.key === 'End') cible = choixVoisin(choix, courant, 'dernier');
    else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      fermer(true);
      return;
    } else if (e.key === 'Tab') {
      fermer(false);
      return;
    } else return;
    e.preventDefault();
    lignes[cible]?.focus({ preventScroll: true });
  }

  /** Un clic hors du bouton et de sa liste la ferme. */
  function clicAilleurs(e: PointerEvent) {
    if (ouvert && racine && e.target instanceof Node && !racine.contains(e.target)) fermer(false);
  }
</script>

<svelte:window onpointerdown={clicAilleurs} />

<div class="deroulant" bind:this={racine}>
  <button
    type="button"
    class={['declencheur', { petit }]}
    aria-haspopup="menu"
    aria-expanded={ouvert}
    aria-controls={`${id}-liste`}
    disabled={desactive}
    bind:this={declencheur}
    onclick={() => (ouvert ? fermer(false) : void ouvrir('premier'))}
    onkeydown={toucheDeclencheur}
  >
    <span>{libelle}</span>
    <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2 4l4 4 4-4" /></svg>
  </button>

  {#if ouvert}
    <div
      class="liste"
      id={`${id}-liste`}
      role="menu"
      aria-label={libelle}
      tabindex="-1"
      popover="manual"
      style:--haut={`${place.haut}px`}
      style:--gauche={`${place.gauche}px`}
      style:--largeur={`${place.largeur}px`}
      bind:this={liste}
      onkeydown={toucheListe}
    >
      {#each choix as element, i (element.id)}
        <button
          type="button"
          role="menuitem"
          class="choix"
          tabindex="-1"
          aria-disabled={element.desactive === true}
          bind:this={lignes[i]}
          onclick={() => choisir(element)}>{element.libelle}</button
        >
      {/each}
    </div>
  {/if}
</div>

<style>
  .deroulant {
    position: relative;
    display: inline-block;
  }

  /* Le biais et le contour cyan des boutons secondaires (Bouton.svelte), avec une flèche. */
  .declencheur {
    --biais: polygon(10px 0, 100% 0, calc(100% - 10px) 100%, 0 100%);
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    min-width: 160px;
    height: 38px;
    padding: 0 26px;
    border: 0;
    cursor: pointer;
    clip-path: var(--biais);
    background: var(--cyan);
    color: var(--cyan);
    font: 700 13px var(--police);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .declencheur::before {
    content: '';
    position: absolute;
    inset: 1px;
    clip-path: var(--biais);
    background: var(--panneau);
  }

  .declencheur span,
  .declencheur svg {
    position: relative;
  }

  .declencheur svg {
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
  }

  .declencheur.petit {
    min-width: 0;
    height: 30px;
    padding: 0 20px;
    font-size: 11.5px;
    letter-spacing: 0.1em;
  }

  .declencheur:focus-visible {
    outline: none;
  }

  .declencheur:focus-visible::before {
    box-shadow: inset 0 0 0 2px var(--ambre);
  }

  .declencheur:hover:not(:disabled) {
    filter: brightness(1.15);
  }

  .declencheur:disabled {
    opacity: 0.5;
    cursor: default;
  }

  /* Un panneau au liseré fin, à coins coupés, posé sous le bouton (couche du dessus, placé à l'ouverture). */
  .liste {
    position: fixed;
    inset: auto;
    top: var(--haut);
    left: var(--gauche);
    display: flex;
    flex-direction: column;
    min-width: var(--largeur);
    margin: 0;
    padding: 6px;
    border: 1px solid var(--cyan);
    background: var(--panneau);
    clip-path: polygon(0 0, calc(100% - 10px) 0, 100% 10px, 100% 100%, 10px 100%, 0 calc(100% - 10px));
  }

  .choix {
    padding: 8px 12px;
    border: 0;
    background: none;
    color: var(--texte);
    font: 14px var(--police);
    text-align: left;
    white-space: nowrap;
    cursor: pointer;
  }

  .choix:hover:not([aria-disabled='true']),
  .choix:focus-visible {
    outline: none;
    background: color-mix(in srgb, var(--cyan) 14%, transparent);
    color: var(--cyan);
  }

  .choix[aria-disabled='true'] {
    color: var(--texte-2);
    opacity: 0.6;
    cursor: default;
  }
</style>
