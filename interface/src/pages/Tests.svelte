<!-- Ce qui prouve que la protection tient : le résolveur, Windows, les fuites d'IP et les navigateurs. -->
<script lang="ts">
  import { Bouton, Panneau, SousOnglets } from 'aria-interface';
  import { lireNavigateurs, mesurerIp, testerResolveur, type Adresses, type EssaiResolveur, type Navigateur } from '../api';
  import Puce from '../composants/Puce.svelte';
  import { comparer } from '../protection';
  import { agir, situation } from '../situation.svelte';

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
  let essai = $state.raw<EssaiResolveur | null>(null);
  let apres = $state.raw<Adresses | null>(null);
  let navigateurs = $state.raw<Navigateur[] | null>(null);
  const actif = $derived(situation.niveau !== 'aucun');
  const protege = $derived(situation.niveau === 'discret');
  const verdict = $derived(protege && apres && situation.avant ? comparer(situation.avant, apres) : null);

  function lancer(): void {
    void agir(
      async () => {
        if (onglet === 'resolveur') essai = await testerResolveur();
        else if (onglet === 'fuites') apres = await mesurerIp();
        else navigateurs = await lireNavigateurs();
      },
      'Tests terminés.',
      signaler,
    );
  }

  const lignes = $derived([
    { nom: 'Résolution locale', detail: 'Unbound répond sur 127.0.0.1', ok: essai?.resolution },
    { nom: 'Validation DNSSEC', detail: 'Une signature cassée doit être rejetée', ok: essai?.dnssec },
    { nom: 'Windows passe par Aria', detail: 'Un nom connu du seul résolveur de l’appli', ok: essai?.windows },
  ]);
</script>

<h1>Tests</h1>
<p class="sous-titre">Vérifier que ce que l’appli annonce est vrai.</p>
<SousOnglets {onglets} bind:actif={onglet} />

<Panneau titre="Résultats" accentue>
  {#if onglet === 'navigateurs'}
    {#each navigateurs ?? [] as n (n.nom)}
      <div class="rangee">
        <span class="quoi">{n.nom}<small>{n.mode}{n.impose ? ' (imposé par stratégie)' : ''}</small></span>
        <Puce ton={n.contourne ? 'alerte' : 'ok'} texte={n.contourne ? 'contourne' : 'respecte Windows'} />
      </div>
    {:else}
      <p class="aide">{navigateurs ? 'Aucun navigateur reconnu.' : 'Lance les tests pour lire leurs réglages.'}</p>
    {/each}
    <p class="aide">
      Pour qu’un navigateur passe par ton résolveur, désactive « DNS sécurisé » (ou « DNS via HTTPS » dans Firefox).
    </p>
  {:else if onglet === 'fuites'}
    <div class="rangee">
      <span class="quoi">IPv4 publique<small>{apres ? (apres.v4 ?? 'aucune') : 'à mesurer'}</small></span>
      <Puce ton={verdict ? (verdict.v4 ? 'ok' : 'alerte') : 'attente'} texte={verdict ? (verdict.v4 ? 'masquée' : 'fuite') : 'en attente'} />
    </div>
    <div class="rangee">
      <span class="quoi">IPv6 publique<small>{apres ? (apres.v6 ?? 'aucune ne sort') : 'à mesurer'}</small></span>
      <Puce ton={verdict ? (verdict.v6 ? 'ok' : 'alerte') : 'attente'} texte={verdict ? (verdict.v6 ? 'masquée' : 'fuite') : 'en attente'} />
    </div>
    <p class="aide">
      {#if verdict}
        {verdict.detail}
      {:else if protege && !situation.avant}
        Pour comparer avec ton adresse d’origine, désactive puis réactive la protection.
      {:else}
        La comparaison se fait protection active. La mesure interroge ipify.org.
      {/if}
    </p>
  {:else}
    {#each lignes as ligne (ligne.nom)}
      <div class="rangee">
        <span class="quoi">{ligne.nom}<small>{ligne.detail}</small></span>
        <Puce ton={ligne.ok === undefined ? 'attente' : ligne.ok ? 'ok' : 'alerte'} texte={ligne.ok === undefined ? 'en attente' : ligne.ok ? 'bon' : 'raté'} />
      </div>
    {/each}
    <p class="aide">{actif ? (essai?.detail ?? '') : 'Démarre d’abord le résolveur.'}</p>
  {/if}
  <div class="actions">
    <Bouton genre="principal" desactive={situation.occupe || (onglet === 'resolveur' && !actif)} onclick={lancer}>
      {situation.occupe ? 'En cours…' : 'Lancer les tests'}
    </Bouton>
  </div>
</Panneau>
