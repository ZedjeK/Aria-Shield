<!-- Le résolveur DNS : le démarrer et le tester, bloquer les pubs, puis l'imposer à tout Windows. -->
<script lang="ts">
  import { Bouton, CarteChoix, Panneau, SousOnglets } from 'aria-interface';
  import Exemple from '../composants/Exemple.svelte';
  import Puce from '../composants/Puce.svelte';
  import { CARTES, DOMAINES_BLOQUES, PAS_ENCORE, apercu } from '../factice.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const onglets = [
    { id: 'resolveur', titre: 'Résolveur' },
    { id: 'blocage', titre: 'Blocage des pubs' },
    { id: 'cartes', titre: 'Cartes réseau' },
  ];
  let onglet = $state('resolveur');
  let blocage = $state(true);
  let liste = $state<'petite' | 'grande'>('petite');
  const actif = $derived(apercu.niveau !== 'aucun');
  const protege = $derived(apercu.niveau === 'discret');
  const pasEncore = () => signaler(PAS_ENCORE);
</script>

<h1>Résolveur DNS</h1>
<p class="sous-titre">Unbound, chez toi : récursion complète, DNSSEC, aucun DNS tiers.</p>
<Exemple />
<SousOnglets {onglets} bind:actif={onglet} />

{#if onglet === 'resolveur'}
  <Panneau titre="Résolveur" accentue>
    <div class="rangee">
      <span class="quoi">Résolution locale<small>Unbound répond sur 127.0.0.1</small></span>
      <Puce ton={actif ? 'ok' : 'attente'} texte={actif ? 'réussie' : 'en attente'} />
    </div>
    <div class="rangee">
      <span class="quoi">Validation DNSSEC<small>Une signature cassée doit être rejetée</small></span>
      <Puce ton={actif ? 'ok' : 'attente'} texte={actif ? 'réussie' : 'en attente'} />
    </div>
    <div class="actions">
      <Bouton genre="discret" desactive={!actif} onclick={pasEncore}>Tester</Bouton>
      {#if actif}
        <Bouton genre="principal" desactive={protege} onclick={() => (apercu.niveau = 'aucun')}>Arrêter</Bouton>
      {:else}
        <Bouton genre="principal" onclick={() => (apercu.niveau = 'resolveur')}>Démarrer le résolveur</Bouton>
      {/if}
    </div>
    {#if protege}<p class="aide">Fait partie de la protection active : désactive-la depuis l’Accueil.</p>{/if}
  </Panneau>
{:else if onglet === 'blocage'}
  <Panneau titre="Bloquer les pubs et les traceurs" accentue>
    <label class="case">
      <input type="checkbox" bind:checked={blocage} />
      <span>Bloquer les pubs et les traceurs</span>
    </label>
    <p class="aide">
      Seuls des noms de domaine valides sortent de la liste : une liste piégée ne peut rien rediriger, seulement bloquer.
    </p>
    <div class="deux">
      <CarteChoix groupe="liste" valeur="petite" titre="Petite liste" bind:choisie={liste}>
        Peu de faux blocages
      </CarteChoix>
      <CarteChoix groupe="liste" valeur="grande" titre="Grande liste" bind:choisie={liste}>
        Bloque plus, casse parfois un site
      </CarteChoix>
    </div>
    <div class="actions">
      <Bouton genre="discret" onclick={pasEncore}>Suspendre 10 min</Bouton>
      <Bouton genre="principal" desactive={!blocage} onclick={pasEncore}>Mettre à jour la liste</Bouton>
    </div>
  </Panneau>
  <div class="deux">
    <Panneau titre="Domaines les plus bloqués">
      {#each DOMAINES_BLOQUES as domaine (domaine.nom)}
        <div class="rangee">
          <span class="quoi code">{domaine.nom}<small>{domaine.fois} fois depuis le lancement</small></span>
          <Bouton genre="discret" petit onclick={pasEncore}>Débloquer</Bouton>
        </div>
      {/each}
      <p class="aide">Si un site ne marche plus, le coupable est souvent ici.</p>
    </Panneau>
    <Panneau titre="Exceptions">
      <div class="case">
        <input type="text" class="code" placeholder="suivi.exemple.fr" maxlength="253" aria-label="Domaine à ne pas bloquer" />
        <Bouton genre="discret" petit onclick={pasEncore}>Ajouter</Bouton>
      </div>
      <p class="aide">Un domaine ajouté ici, et ses sous-domaines, ne seront plus bloqués.</p>
    </Panneau>
  </div>
{:else}
  <Panneau titre="Utiliser pour tout Windows" accentue>
    <label class="case">
      <input
        type="checkbox"
        checked={actif}
        disabled={protege}
        onchange={(e) => (apercu.niveau = e.currentTarget.checked ? 'resolveur' : 'aucun')}
      />
      <span>Toutes tes cartes réseau passent par Unbound</span>
    </label>
    <p class="aide">
      Ta configuration d’origine est notée avant toute modification, et remise si tu coupes ou si tu quittes l’appli.
    </p>
    {#each CARTES as carte (carte.nom)}
      <div class="rangee">
        <span class="quoi">{carte.nom}<small class="code">{actif ? carte.avec : carte.sans}</small></span>
        <Puce ton={actif ? 'ok' : 'attente'} texte={actif ? 'Aria' : 'DNS de ta box'} />
      </div>
    {/each}
  </Panneau>
{/if}
