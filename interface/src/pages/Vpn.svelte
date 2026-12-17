<!-- Le VPN : le carnet de profils WireGuard, puis l'état du tunnel. -->
<script lang="ts">
  import { Bouton, Panneau, SousOnglets } from 'aria-interface';
  import { onMount } from 'svelte';
  import { carnet, chargerProfils } from '../carnet.svelte';
  import Exemple from '../composants/Exemple.svelte';
  import ListeProfils from '../composants/ListeProfils.svelte';
  import Puce from '../composants/Puce.svelte';
  import { PAS_ENCORE, apercu } from '../factice.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const onglets = [
    { id: 'profils', titre: 'Profils' },
    { id: 'tunnel', titre: 'Tunnel' },
  ];
  let onglet = $state('profils');
  const ouvert = $derived(apercu.niveau === 'discret');
  const profil = $derived(carnet.profils.find((p) => p.actif));

  onMount(() => void chargerProfils());
</script>

<h1>VPN</h1>
<p class="sous-titre">WireGuard, avec la configuration de ton fournisseur.</p>
<SousOnglets {onglets} bind:actif={onglet} />

{#if onglet === 'profils'}
  <ListeProfils {signaler} />
{:else}
  <Exemple />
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
    <div class="rangee"><span class="quoi">Dernière poignée de main</span><span>{ouvert ? 'il y a 12 s' : '—'}</span></div>
    <div class="rangee"><span class="quoi">Reçu / envoyé</span><span>{ouvert ? '48 Mo / 3,2 Mo' : '—'}</span></div>
    <div class="actions">
      <Bouton genre="principal" desactive={ouvert} onclick={() => signaler(PAS_ENCORE)}>Tester la connexion</Bouton>
    </div>
  </Panneau>
{/if}
