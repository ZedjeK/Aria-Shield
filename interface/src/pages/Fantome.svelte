<!-- Le mode Fantôme : Tor Browser, et comment s'en servir sans se faire reconnaître. -->
<script lang="ts">
  import { Bouton, Panneau } from 'aria-interface';
  import { onMount } from 'svelte';
  import Puce from '../composants/Puce.svelte';
  import { situation } from '../situation.svelte';
  import { chercher, lireTor, mettreAJour, ouvrirTor, tor } from '../tor.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();
  const protege = $derived(situation.niveau === 'discret');
  const installee = $derived(tor.etat?.installee ?? null);

  onMount(() => void lireTor());
</script>

<h1>Mode Fantôme</h1>
<p class="sous-titre">Tor Browser fait rebondir ta navigation sur trois relais : aucun site ne peut la relier à ton IP.</p>

<div class="deux">
  <Panneau titre="Tor Browser" accentue>
    <div class="rangee">
      <span class="quoi">
        Version
        <small>{installee ?? `${tor.etat?.livree ?? '…'}, installée au premier lancement`}</small>
      </span>
      {#if tor.nouvelle}
        <Puce ton="alerte" texte={`${tor.nouvelle} disponible`} />
      {:else}
        <Puce ton={installee ? 'ok' : 'attente'} texte={installee ? (tor.etat?.enMarche ? 'en marche' : 'prêt') : 'à installer'} />
      {/if}
    </div>
    <p class="aide">
      {tor.occupe || 'La signature de chaque installeur est vérifiée avant de l’exécuter. Les mises à jour sont proposées, jamais imposées.'}
    </p>
    <div class="actions">
      {#if tor.nouvelle}
        <Bouton genre="secondaire" desactive={tor.occupe !== ''} onclick={() => void mettreAJour(signaler)}>
          Mettre à jour
        </Bouton>
      {:else}
        <Bouton genre="discret" desactive={tor.occupe !== ''} onclick={() => void chercher(signaler)}>
          Vérifier les mises à jour
        </Bouton>
      {/if}
      <Bouton genre="principal" desactive={tor.occupe !== ''} onclick={() => void ouvrirTor(signaler)}>
        Lancer Tor Browser
      </Bouton>
    </div>
  </Panneau>
  <Panneau titre="Pour bien l’utiliser">
    <div class="rangee">
      <span class="quoi">
        Mode Discret actif
        <small>{protege ? 'Ton FAI ne voit même pas Tor' : 'Recommandé : sinon ton FAI voit que tu utilises Tor'}</small>
      </span>
      <Puce ton={protege ? 'ok' : 'alerte'} texte={protege ? 'oui' : 'non'} />
    </div>
    <div class="rangee">
      <span class="quoi">Lancé sans droits administrateur<small>Jamais en administrateur</small></span>
      <Puce ton="ok" texte="oui" />
    </div>
    <p class="aide">
      Seul ce que tu fais dans Tor Browser est anonyme. N’y connecte pas tes comptes, n’y installe pas d’extensions et
      n’agrandis pas la fenêtre : ce sont les trois façons classiques de se faire reconnaître.
    </p>
  </Panneau>
</div>
