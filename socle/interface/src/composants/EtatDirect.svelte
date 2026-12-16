<!--
  L'état en direct, en haut à droite de chaque page : une pastille par élément suivi (rectangle, point lumineux, nom,
  détail). Le point prend la couleur de son état. Quand la place manque (fenêtre étroite, tâche en cours qui ajoute sa
  pastille), les pastilles se resserrent d'elles-mêmes : d'abord sans le détail, puis le point seul ; le nom et le
  détail restent dans l'infobulle et pour les lecteurs d'écran. Elles ne passent jamais sous les boutons de la
  fenêtre : ce qui ne tient toujours pas est coupé.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import { couleurTon, partRemplie, type Pastille } from '../menu';

  interface Props {
    pastilles: Pastille[];
  }

  let { pastilles }: Props = $props();

  /** 0 : nom et détail ; 1 : sans le détail ; 2 : le point seul. */
  let niveau = $state(0);
  let liste = $state<HTMLUListElement | null>(null);

  /** Repart du plus complet, puis resserre tant que les pastilles débordent de leur place. */
  async function ajuster(element: HTMLUListElement) {
    niveau = 0;
    await tick();
    while (niveau < 2 && element.scrollWidth > element.clientWidth) {
      niveau += 1;
      await tick();
    }
  }

  // La place change avec la fenêtre et le chemin ; le contenu, avec les pastilles (une tâche qui commence ou finit).
  $effect(() => {
    const element = liste;
    if (element === null) return;
    void pastilles.map((p) => `${p.nom}${p.detail}`).join();
    void ajuster(element);
    const observateur = new ResizeObserver(() => void ajuster(element));
    const parent = element.parentElement;
    if (parent) observateur.observe(parent);
    return () => observateur.disconnect();
  });
</script>

<ul class={['etat-direct', `niveau-${niveau}`]} aria-label="État en direct" bind:this={liste}>
  {#each pastilles as pastille (pastille.nom)}
    <li title={`${pastille.nom} : ${pastille.detail}`} class:remplie={partRemplie(pastille.remplissage) !== undefined} style:--part={partRemplie(pastille.remplissage)}>
      <span class="point" style:background={couleurTon(pastille.ton)} style:color={couleurTon(pastille.ton)}></span>
      <span class="nom">{pastille.nom}</span>
      <span class="detail code">{pastille.detail}</span>
    </li>
  {/each}
</ul>

<style>
  .etat-direct {
    display: flex;
    flex-wrap: nowrap;
    flex: 0 1 auto;
    gap: 8px;
    min-width: 0;
    margin: 0;
    padding: 0;
    overflow: hidden;
    list-style: none;
  }

  li {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
    padding: 5px 12px;
    border: 1px solid var(--ligne);
    background: color-mix(in srgb, var(--panneau) 85%, transparent);
    font-size: 11px;
  }

  /* La part remplie (la mémoire d'une carte graphique) : un fond bleu, la couleur de l'information, de gauche à droite. */
  li.remplie {
    background: linear-gradient(
        to right,
        color-mix(in srgb, var(--bleu) 30%, transparent) var(--part),
        transparent var(--part)
      ),
      color-mix(in srgb, var(--panneau) 85%, transparent);
  }

  .point {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    box-shadow: 0 0 6px currentColor;
  }

  .nom {
    font-weight: 600;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    white-space: nowrap;
  }

  /* Un détail long (le nom d'un fichier chargé) est coupé : il reste entier dans l'infobulle. */
  .detail {
    max-width: 22ch;
    overflow: hidden;
    color: var(--texte-2);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Resserré : le texte caché reste lu par les lecteurs d'écran. */
  .niveau-1 .detail,
  .niveau-2 .detail,
  .niveau-2 .nom {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .niveau-2 li {
    padding: 5px 9px;
  }
</style>
