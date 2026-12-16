<!--
  Les derniers fichiers ouverts (Appli::fichiers_recents), posés sur la page : un clic rouvre le fichier. Un fichier
  qui n'existe plus reste dans la liste, grisé, sans se rouvrir. L'appli fournit ce qui ouvre un fichier (`ouvrir`) :
  le socle l'a d'abord rendu accessible (rouvrirRecent).
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { lireRecents, messageErreur, rouvrirRecent, type FichierRecent } from '../api';
  import Bouton from '../composants/Bouton.svelte';
  import Dialogue from '../composants/Dialogue.svelte';
  import Panneau from '../composants/Panneau.svelte';

  interface Props {
    /** Ouvre le fichier choisi, comme après la fenêtre « Ouvrir » ; le dialogue est déjà fermé. */
    ouvrir: (chemin: string) => void;
    fermer: () => void;
  }

  let { ouvrir, fermer }: Props = $props();
  let recents = $state.raw<FichierRecent[] | null>(null);
  let etat = $state('Lecture de la liste…');
  let erreur = $state(false);

  onMount(() => {
    void (async () => {
      try {
        recents = (await lireRecents()) ?? [];
        etat = '';
      } catch (e) {
        etat = messageErreur(e);
        erreur = true;
      }
    })();
  });

  async function choisir(fichier: FichierRecent) {
    try {
      await rouvrirRecent(fichier.chemin);
      fermer();
      ouvrir(fichier.chemin);
    } catch (e) {
      etat = messageErreur(e);
      erreur = true;
    }
  }
</script>

<Dialogue titre="Fichiers récents" {fermer}>
  <Panneau titre="Les derniers ouverts">
    {#if recents === null}
      <p class="aide">…</p>
    {:else if recents.length === 0}
      <p class="aide">Aucun fichier récent : ceux que tu ouvres viendront ici.</p>
    {:else}
      <ul>
        {#each recents as fichier (fichier.chemin)}
          <li>
            <button
              type="button"
              class="fichier"
              disabled={!fichier.existe}
              title={fichier.chemin}
              onclick={() => void choisir(fichier)}
            >
              <span class="nom">{fichier.nom}</span>
              <span class="chemin code">{fichier.existe ? fichier.chemin : `introuvable : ${fichier.chemin}`}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </Panneau>

  {#snippet pied()}
    <p class="etat" class:erreur role="status">{etat}</p>
    <Bouton genre="discret" onclick={fermer}>Fermer</Bouton>
  {/snippet}
</Dialogue>

<style>
  ul {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 50vh;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  .fichier {
    display: flex;
    flex-direction: column;
    gap: 2px;
    width: 100%;
    padding: 8px 10px;
    border: 0;
    border-left: 2px solid transparent;
    background: none;
    color: var(--texte);
    text-align: left;
    cursor: pointer;
  }

  .fichier:hover:not(:disabled),
  .fichier:focus-visible {
    outline: none;
    border-left-color: var(--cyan);
    background: color-mix(in srgb, var(--cyan) 10%, transparent);
  }

  .fichier:disabled {
    cursor: default;
    opacity: 0.55;
  }

  .nom {
    font-weight: 700;
  }

  .chemin {
    overflow: hidden;
    color: var(--texte-2);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .etat {
    flex: 1;
    margin: 0;
    color: var(--texte-2);
  }

  .etat.erreur {
    color: var(--rouge);
  }
</style>
