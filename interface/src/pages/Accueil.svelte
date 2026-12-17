<!--
  L'Accueil : le niveau de protection en grand, les moteurs (chaque ligne mène à sa page), puis le mode et son action,
  qui s'adapte à la situation.
-->
<script lang="ts">
  import { Bouton, CarteChoix, Panneau, type Identite } from 'aria-interface';
  import { onMount } from 'svelte';
  import { carnet, chargerProfils } from '../carnet.svelte';
  import Exemple from '../composants/Exemple.svelte';
  import Puce from '../composants/Puce.svelte';
  import Restes012 from '../composants/Restes012.svelte';
  import { PAS_ENCORE, apercu } from '../factice.svelte';
  import { moteurs, titreDuNiveau } from '../protection';

  interface Props {
    identite: Identite | null;
    signaler: (texte: string, erreur?: boolean) => void;
    ouvrir: (page: string) => void;
  }

  let { identite, signaler, ouvrir }: Props = $props();

  let mode = $state<'discret' | 'fantome'>('discret');
  const titre = $derived(titreDuNiveau(apercu.niveau));
  const protege = $derived(apercu.niveau === 'discret');
  const profil = $derived(carnet.profils.find((p) => p.actif));

  onMount(() => void chargerProfils());
</script>

<h1>Accueil</h1>
{#if identite}<p class="sous-titre">{identite.promesse}</p>{/if}
<Exemple />
<Restes012 {signaler} />

<Panneau titre="Niveau de protection">
  <p class={['mot', apercu.niveau !== 'aucun' && 'ferme']}>{titre.mot}</p>
  <p class="aide">{titre.explication}</p>
</Panneau>

<div class="deux">
  <Panneau titre="Moteurs">
    {#each moteurs(apercu.niveau) as moteur (moteur.nom)}
      <button type="button" class="rangee moteur" onclick={() => ouvrir(moteur.page)}>
        <span class="quoi">{moteur.nom}<small>{moteur.detail}</small></span>
        <Puce ton={moteur.actif ? 'ok' : 'attente'} texte={moteur.actif ? 'actif' : 'au repos'} />
      </button>
    {/each}
  </Panneau>

  <Panneau titre="Mode" accentue>
    <CarteChoix groupe="mode" valeur="discret" titre="Discret" bind:choisie={mode}>VPN et DNS chez toi</CarteChoix>
    <CarteChoix groupe="mode" valeur="fantome" titre="Fantôme" bind:choisie={mode}>Tout passe par Tor</CarteChoix>
    <p class="aide">
      {#if mode === 'fantome'}
        {protege
          ? 'Tor passera à travers ton VPN : ton FAI ne verra même pas Tor.'
          : 'Active d’abord le mode Discret, pour que ton FAI ne voie pas Tor.'}
      {:else if protege}
        Tunnel, kill switch et DNS de Windows sont actifs. Tout revient comme avant à la désactivation.
      {:else}
        Résolveur, DNS de Windows, tunnel vers {profil?.nom ?? 'ton VPN'} et kill switch, en un clic.
      {/if}
    </p>
    <div class="actions">
      <Bouton genre="discret" onclick={() => signaler(PAS_ENCORE)}>Tout restaurer</Bouton>
      {#if mode === 'fantome'}
        <Bouton genre="principal" onclick={() => ouvrir('fantome')}>Ouvrir le mode Fantôme</Bouton>
      {:else if protege}
        <Bouton genre="principal" onclick={() => (apercu.niveau = 'aucun')}>Désactiver la protection</Bouton>
      {:else}
        <Bouton genre="principal" onclick={() => (apercu.niveau = 'discret')}>Activer la protection</Bouton>
      {/if}
    </div>
  </Panneau>
</div>

<style>
  .mot {
    margin: 0;
    color: var(--texte-2);
    font-size: 40px;
    font-weight: 700;
    letter-spacing: 0.04em;
  }

  .mot.ferme {
    color: var(--cyan);
  }

  .moteur {
    width: 100%;
    background: none;
    border-width: 0 0 1px;
    border-style: solid;
    border-color: var(--ligne);
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .moteur:hover .quoi {
    color: var(--cyan);
  }
</style>
