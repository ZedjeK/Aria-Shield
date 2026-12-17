<!-- Le VPN : le carnet de profils WireGuard, puis l'état du tunnel. -->
<script lang="ts">
  import { Bouton, Panneau, SousOnglets } from 'aria-interface';
  import { onMount } from 'svelte';
  import { testerProfil } from '../api';
  import { carnet, chargerProfils } from '../carnet.svelte';
  import ListeProfils from '../composants/ListeProfils.svelte';
  import Puce from '../composants/Puce.svelte';
  import { age, taille } from '../protection';
  import { agir, situation } from '../situation.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const onglets = [
    { id: 'profils', titre: 'Profils' },
    { id: 'tunnel', titre: 'Tunnel' },
  ];
  let onglet = $state('profils');
  const ouvert = $derived(situation.tunnel.actif);
  const profil = $derived(carnet.profils.find((p) => p.actif));
  const trafic = $derived(
    ouvert ? `${taille(situation.tunnel.recus ?? 0)} / ${taille(situation.tunnel.envoyes ?? 0)}` : '—',
  );

  function tester(): void {
    if (!profil) return;
    void agir(() => testerProfil(profil.id), `Le serveur de « ${profil.nom} » répond.`, signaler);
  }

  onMount(() => void chargerProfils());
</script>

<h1>VPN</h1>
<p class="sous-titre">WireGuard, avec la configuration de ton fournisseur.</p>
<SousOnglets {onglets} bind:actif={onglet} />

{#if onglet === 'profils'}
  <ListeProfils {signaler} />
{:else}
  <Panneau titre="Tunnel" accentue>
    <div class="rangee">
      <span class="quoi">État</span>
      <Puce ton={ouvert ? 'ok' : 'attente'} texte={ouvert ? 'ouvert, tout le trafic' : 'fermé'} />
    </div>
    <div class="rangee"><span class="quoi">Serveur</span><span>{profil?.nom ?? 'aucun profil'}</span></div>
    <div class="rangee">
      <span class="quoi">Kill switch<small>Rien ne sort hors du tunnel, même pendant un changement de serveur</small></span>
      <Puce ton={ouvert ? 'ok' : 'attente'} texte={ouvert ? 'armé' : 'inactif'} />
    </div>
    <div class="rangee">
      <span class="quoi">Dernière poignée de main</span>
      <span>{ouvert ? age(situation.tunnel.poigneeDeMain) : '—'}</span>
    </div>
    <div class="rangee"><span class="quoi">Reçu / envoyé</span><span>{trafic}</span></div>
    <div class="actions">
      <Bouton genre="principal" desactive={ouvert || !profil || situation.occupe} onclick={tester}>
        {situation.occupe ? 'En cours…' : 'Tester la connexion'}
      </Bouton>
    </div>
    <p class="aide">
      {ouvert
        ? 'Désactive la protection pour tester un profil.'
        : 'Dix secondes pour joindre le serveur, sans toucher à ta connexion.'}
    </p>
  </Panneau>
{/if}
