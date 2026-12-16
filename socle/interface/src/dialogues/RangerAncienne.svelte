<!--
  Le rangement de ce que l'ancienne version a laissé, posé sur la page (proposé une fois à l'ouverture de la
  fenêtre, puis depuis les Paramètres) : ce qui sera rangé, puis le bilan. Rien n'est supprimé : tout va dans sauvegardes\ancienne-version-<date>\, et se restaure à la main.
-->
<script lang="ts">
  import { messageErreur, rangerAncienneVersion } from '../api';
  import type { ApercuAncienneVersion, RangementAncienneVersion } from '../api';
  import { ligneReste, placeRestes } from '../ancienne';
  import ASavoir from '../composants/ASavoir.svelte';
  import Bouton from '../composants/Bouton.svelte';
  import Dialogue from '../composants/Dialogue.svelte';
  import Panneau from '../composants/Panneau.svelte';

  interface Props {
    apercu: ApercuAncienneVersion;
    /** Ferme le dialogue ; `range` dit si quelque chose a été rangé (les Paramètres relisent alors l'aperçu). */
    fermer: (range: boolean) => void;
  }

  let { apercu, fermer }: Props = $props();
  let enCours = $state(false);
  let bilan = $state<RangementAncienneVersion | null>(null);
  let etat = $state('');
  let erreur = $state(false);
  const bloque = $derived(apercu.enCours.length > 0 || !apercu.repriseFaite);

  function signaler(texte: string, estErreur = false) {
    etat = texte;
    erreur = estErreur;
  }

  async function ranger() {
    enCours = true;
    signaler('Rangement en cours…');
    try {
      const fait = await rangerAncienneVersion();
      bilan = fait;
      if (fait.nonRanges.length > 0) signaler('Une partie n\'a pas pu être rangée : le détail est ci-dessus.', true);
      else signaler('Rangement fait.');
    } catch (e) {
      signaler(messageErreur(e), true);
    } finally {
      enCours = false;
    }
  }
</script>

<Dialogue titre="Ranger l'ancienne version" fermer={() => !enCours && fermer(bilan !== null)}>
  {#if bilan === null}
    <ASavoir>
      Rien n'est supprimé : tout est déplacé dans <span class="code">sauvegardes\ancienne-version-…</span>, d'où tu
      peux le remettre à la main. Les entrées de démarrage y sont notées avant d'être retirées.
    </ASavoir>

    {#if apercu.avertissement}
      <p class="alerte">{apercu.avertissement}</p>
    {/if}

    {#if !apercu.repriseFaite}
      <p class="alerte">Les données de l'ancienne version ne sont pas encore reprises : rien ne se range avant.</p>
    {:else if apercu.enCours.length > 0}
      <p class="alerte">L'ancienne version tourne encore. Ferme-la d'abord :</p>
      <ul>
        {#each apercu.enCours as exe (exe)}<li class="code">{exe}</li>{/each}
      </ul>
    {/if}

    <Panneau titre={`Ce qui sera rangé (${placeRestes(apercu.restes)})`} accentue={!bloque}>
      <ul>
        {#each apercu.restes as reste (reste.chemin)}
          <li class="code">{ligneReste(reste)}</li>
        {/each}
      </ul>
    </Panneau>
  {:else}
    <ASavoir>
      {#if bilan.dossier}
        Tout ce qui a été rangé est dans <span class="code">{bilan.dossier}</span>.
      {:else}
        Il n'y avait plus rien à ranger.
      {/if}
    </ASavoir>

    <Panneau titre="Bilan">
      <ul>
        {#each bilan.ranges as ligne (ligne)}<li class="code">{ligne}</li>{/each}
        {#each bilan.nonRanges as ligne (ligne)}<li class="code ratee">{ligne}</li>{/each}
      </ul>
    </Panneau>
  {/if}

  {#snippet pied()}
    <p class="etat" class:erreur role="status">{etat}</p>
    {#if bilan === null}
      <Bouton genre="discret" desactive={enCours} onclick={() => fermer(false)}>Annuler</Bouton>
      <Bouton genre="principal" desactive={enCours || bloque} onclick={ranger}>Ranger</Bouton>
    {:else}
      <Bouton genre="discret" onclick={() => fermer(true)}>Fermer</Bouton>
    {/if}
  {/snippet}
</Dialogue>

<style>
  ul {
    margin: 0;
    padding-left: 1.2em;
  }

  li + li {
    margin-top: 6px;
  }

  li.ratee {
    color: var(--rouge);
  }

  .alerte {
    margin: 0 0 8px;
    color: var(--orange);
  }

  .code {
    font-family: var(--police-code);
    overflow-wrap: anywhere;
  }

  .etat {
    flex: 1;
    min-height: 1.5em;
    color: var(--texte-2);
  }

  .etat.erreur {
    color: var(--rouge);
  }
</style>
