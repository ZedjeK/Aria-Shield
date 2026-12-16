<!-- Le VPN : le carnet de profils WireGuard, puis l'état du tunnel. -->
<script lang="ts">
  import { Bouton, Panneau, SousOnglets } from 'aria-interface';
  import Exemple from '../composants/Exemple.svelte';
  import Puce from '../composants/Puce.svelte';
  import { PAS_ENCORE, PROFILS, apercu } from '../factice.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const onglets = [
    { id: 'profils', titre: 'Profils' },
    { id: 'tunnel', titre: 'Tunnel' },
  ];
  const champs = [
    'Nom du profil',
    'Clé privée (PrivateKey)',
    'Adresses (Address)',
    'Clé publique du serveur (PublicKey)',
    'Clé partagée (facultative)',
    'Point d’accès (Endpoint)',
    'Keepalive (secondes)',
  ];
  let onglet = $state('profils');
  let saisie = $state(false);
  const ouvert = $derived(apercu.niveau === 'discret');
  const profil = PROFILS.find((p) => p.actif);
  const pasEncore = () => signaler(PAS_ENCORE);
</script>

<h1>VPN</h1>
<p class="sous-titre">WireGuard, avec la configuration de ton fournisseur.</p>
<Exemple />
<SousOnglets {onglets} bind:actif={onglet} />

{#if onglet === 'profils'}
  <Panneau titre="Profils" accentue>
    {#each PROFILS as p (p.id)}
      <div class="rangee">
        <span class="quoi">{p.nom}<small class="code">{p.serveur}</small></span>
        {#if p.actif}
          <Puce ton="ok" texte={ouvert ? 'en cours' : 'actif'} />
        {:else}
          <Bouton genre="discret" petit onclick={pasEncore}>{ouvert ? 'Basculer' : 'Utiliser'}</Bouton>
        {/if}
        <Bouton genre="discret" petit onclick={pasEncore}>Modifier</Bouton>
        <Bouton genre="discret" petit onclick={pasEncore}>Supprimer</Bouton>
      </div>
    {/each}
    <p class="aide">Tes profils restent chiffrés sur ton PC, et les clés ne reviennent jamais dans la fenêtre.</p>
    <div class="actions">
      <Bouton genre="discret" onclick={() => (saisie = !saisie)}>Saisie manuelle</Bouton>
      <Bouton genre="principal" onclick={pasEncore}>Importer un .conf</Bouton>
    </div>
  </Panneau>
  {#if saisie}
    <Panneau titre="Nouveau profil">
      <!-- Désactivé tant que rien n'enregistre : aucune clé ne doit être tapée dans un aperçu. -->
      <fieldset disabled>
        {#each champs as champ (champ)}
          <label>{champ}<input type="text" autocomplete="off" /></label>
        {/each}
      </fieldset>
      <p class="aide">Les champs s’ouvriront avec le tunnel.</p>
    </Panneau>
  {/if}
{:else}
  <Panneau titre="Tunnel" accentue>
    <div class="rangee">
      <span class="quoi">État</span>
      <Puce ton={ouvert ? 'ok' : 'attente'} texte={ouvert ? 'ouvert, tout le trafic' : 'fermé'} />
    </div>
    <div class="rangee"><span class="quoi">Serveur</span><span>{profil?.nom}</span></div>
    <div class="rangee">
      <span class="quoi">Kill switch<small>Rien ne sort hors du tunnel, même pendant un changement de serveur</small></span>
      <Puce ton={ouvert ? 'ok' : 'attente'} texte={ouvert ? 'armé' : 'inactif'} />
    </div>
    <div class="rangee"><span class="quoi">Dernière poignée de main</span><span>{ouvert ? 'il y a 12 s' : '—'}</span></div>
    <div class="rangee"><span class="quoi">Reçu / envoyé</span><span>{ouvert ? '48 Mo / 3,2 Mo' : '—'}</span></div>
    <div class="actions">
      <Bouton genre="principal" desactive={ouvert} onclick={pasEncore}>Tester la connexion</Bouton>
    </div>
  </Panneau>
{/if}

<style>
  fieldset {
    display: grid;
    gap: 10px;
    margin: 0;
    padding: 0;
    border: none;
  }

  label {
    display: grid;
    gap: 3px;
  }

  input:disabled {
    opacity: 0.5;
  }
</style>
