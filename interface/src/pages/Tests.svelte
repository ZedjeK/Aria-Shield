<!-- Ce qui prouve que la protection tient : le résolveur, Windows, les fuites d'IP et les navigateurs. -->
<script lang="ts">
  import { Bouton, Panneau, SousOnglets } from 'aria-interface';
  import Exemple from '../composants/Exemple.svelte';
  import Puce from '../composants/Puce.svelte';
  import { PAS_ENCORE, apercu } from '../factice.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const onglets = [
    { id: 'resolveur', titre: 'Résolveur et Windows' },
    { id: 'fuites', titre: 'Fuites d’IP' },
    { id: 'navigateurs', titre: 'Navigateurs' },
  ];
  let onglet = $state('resolveur');
  const actif = $derived(apercu.niveau !== 'aucun');
  const protege = $derived(apercu.niveau === 'discret');

  const fuites = $derived([
    { nom: 'IPv4 publique', detail: protege ? 'Vue par les sites : 203.0.113.10' : 'Mesurée quand la protection est active', ok: protege },
    { nom: 'IPv6 publique', detail: protege ? 'Aucune IPv6 ne sort' : 'Ton adresse d’origine ne doit jamais apparaître', ok: protege },
    { nom: 'Kill switch', detail: 'Bloque tout ce qui ne passe pas par le tunnel', ok: protege },
  ]);
  const resolveur = $derived([
    { nom: 'Résolution locale', detail: 'Unbound répond sur 127.0.0.1', ok: actif },
    { nom: 'Validation DNSSEC', detail: 'Une signature cassée doit être rejetée', ok: actif },
    { nom: 'Windows passe par Aria', detail: 'Un nom connu du seul résolveur de l’appli', ok: actif },
    { nom: 'Cartes réseau', detail: 'Toutes pointent sur le résolveur', ok: actif },
  ]);
</script>

<h1>Tests</h1>
<p class="sous-titre">Vérifier que ce que l’appli annonce est vrai.</p>
<Exemple />
<SousOnglets {onglets} bind:actif={onglet} />

<Panneau titre="Résultats" accentue>
  {#if onglet === 'navigateurs'}
    <div class="rangee">
      <span class="quoi">Navigateur d’exemple<small>DNS sécurisé désactivé</small></span>
      <Puce ton="ok" texte="respecte Windows" />
    </div>
    <div class="rangee">
      <span class="quoi">Autre navigateur d’exemple<small>DNS sécurisé activé, imposé par stratégie</small></span>
      <Puce ton="alerte" texte="contourne" />
    </div>
    <p class="aide">
      Pour qu’un navigateur passe par ton résolveur, désactive « DNS sécurisé » (ou « DNS via HTTPS » dans Firefox).
    </p>
  {:else}
    {#each onglet === 'fuites' ? fuites : resolveur as ligne (ligne.nom)}
      <div class="rangee">
        <span class="quoi">{ligne.nom}<small>{ligne.detail}</small></span>
        <Puce ton={ligne.ok ? 'ok' : 'attente'} texte={ligne.ok ? 'bon' : 'en attente'} />
      </div>
    {/each}
  {/if}
  <div class="actions">
    <Bouton genre="principal" onclick={() => signaler(PAS_ENCORE)}>Relancer les tests</Bouton>
  </div>
</Panneau>
