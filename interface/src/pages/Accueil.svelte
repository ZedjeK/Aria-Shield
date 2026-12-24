<!--
  L'Accueil : le niveau de protection en grand, les moteurs (chaque ligne mène à sa page), puis le mode et son action,
  qui s'adapte à la situation.
-->
<script lang="ts">
  import { Bouton, CarteChoix, Panneau, type Identite } from 'aria-interface';
  import { onMount } from 'svelte';
  import { carnet, chargerProfils } from '../carnet.svelte';
  import Puce from '../composants/Puce.svelte';
  import Restes012 from '../composants/Restes012.svelte';
  import { demarrerResolveur } from '../api';
  import { moteurs, titreDuNiveau } from '../protection';
  import { activer, changer, chercherDnsReste, desactiver, remettreDns, situation } from '../situation.svelte';
  import { lireTor, mettreAJour, tor } from '../tor.svelte';

  interface Props {
    identite: Identite | null;
    signaler: (texte: string, erreur?: boolean) => void;
    ouvrir: (page: string) => void;
  }

  let { identite, signaler, ouvrir }: Props = $props();

  let mode = $state<'discret' | 'fantome'>('discret');
  const titre = $derived(titreDuNiveau(situation.niveau, situation.tunnel.verrou));
  const protege = $derived(situation.niveau === 'discret');
  const profil = $derived(carnet.profils.find((p) => p.actif));
  const lesMoteurs = $derived(
    moteurs(situation.niveau, carnet.lu ? profil !== undefined : null, tor.etat && tor.etat.installee !== null),
  );

  onMount(() => {
    void chargerProfils();
    void chercherDnsReste();
    void lireTor();
  });
</script>

<h1>Accueil</h1>
{#if identite}<p class="sous-titre">{identite.promesse}</p>{/if}
<Restes012 {signaler} />

{#if situation.dnsReste && situation.niveau === 'aucun'}
  <Panneau titre="Ton DNS est resté sur Aria">
    <p class="aide">
      Aria s’est arrêtée sans pouvoir remettre ton DNS : Windows interroge encore ton résolveur, qui ne tourne plus. Les
      sites ne s’ouvriront pas tant que tu n’as pas remis ton DNS, ou repris ta protection.
    </p>
    <div class="actions">
      <Bouton genre="secondaire" desactive={situation.occupe} onclick={() => void remettreDns(signaler)}>
        Remettre mon DNS
      </Bouton>
    </div>
  </Panneau>
{/if}

{#if tor.nouvelle}
  <Panneau titre="Tor Browser">
    <p class="aide">{tor.occupe || `La version ${tor.nouvelle} est disponible.`}</p>
    <div class="actions">
      <Bouton genre="discret" onclick={() => (tor.nouvelle = null)}>Plus tard</Bouton>
      <Bouton genre="secondaire" desactive={tor.occupe !== ''} onclick={() => void mettreAJour(signaler)}>
        Mettre à jour
      </Bouton>
    </div>
  </Panneau>
{/if}

{#if situation.aReprendre !== 'aucune' && situation.niveau === 'aucun'}
  <Panneau titre="Reprendre ta protection">
    <p class="aide">
      Ta dernière protection était {situation.aReprendre === 'discret' ? 'le mode Discret' : 'le résolveur seul'}. La
      reprendre demande l’accord de Windows.
    </p>
    <div class="actions">
      <Bouton genre="discret" onclick={() => (situation.aReprendre = 'aucune')}>Plus tard</Bouton>
      <Bouton
        genre="secondaire"
        desactive={situation.occupe}
        onclick={() =>
          void (situation.aReprendre === 'discret'
            ? activer(signaler)
            : changer(demarrerResolveur, 'Résolveur démarré.', signaler))}
      >
        Reprendre
      </Bouton>
    </div>
  </Panneau>
{/if}

<Panneau titre="Niveau de protection">
  <p class={['mot', situation.niveau !== 'aucun' && 'ferme']}>{titre.mot}</p>
  <p class="aide">{titre.explication}</p>
</Panneau>

<div class="deux">
  <Panneau titre="Moteurs">
    {#each lesMoteurs as moteur (moteur.nom)}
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
      <Bouton genre="discret" desactive={situation.occupe} onclick={() => void desactiver(signaler, 'Windows est revenu comme avant.')}>
        Tout restaurer
      </Bouton>
      {#if mode === 'fantome'}
        <Bouton genre="principal" onclick={() => ouvrir('fantome')}>Ouvrir le mode Fantôme</Bouton>
      {:else if protege}
        <Bouton genre="principal" desactive={situation.occupe} onclick={() => void desactiver(signaler)}>
          Désactiver la protection
        </Bouton>
      {:else}
        <Bouton genre="principal" desactive={situation.occupe} onclick={() => void activer(signaler)}>
          {situation.occupe ? 'Activation…' : 'Activer la protection'}
        </Bouton>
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
