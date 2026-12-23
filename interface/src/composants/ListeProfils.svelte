<!-- Le carnet : choisir, modifier, supprimer, importer des fichiers .conf. -->
<script lang="ts">
  import { Bouton, Dialogue, Panneau, choisirFichiers } from 'aria-interface';
  import { onMount } from 'svelte';
  import { basculerProfil, choisirProfil, importerProfils, supprimerProfil, type Importe, type Profil } from '../api';
  import { carnet, chargerProfils, poserProfils } from '../carnet.svelte';
  import { bilanImport } from '../profils';
  import { agir as agirSurLaProtection, situation } from '../situation.svelte';
  import FormulaireProfil from './FormulaireProfil.svelte';
  import Puce from './Puce.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  // `null` : un profil neuf ; `undefined` : le formulaire est fermé.
  let modifie = $state<Profil | null | undefined>(undefined);
  let aSupprimer = $state<Profil | null>(null);
  let importes = $state.raw<Importe[]>([]);

  onMount(() => void chargerProfils());

  async function agir(action: () => Promise<Profil[]>, fait: string): Promise<void> {
    try {
      poserProfils(await action());
      signaler(fait);
    } catch (e) {
      signaler(String(e), true);
    }
  }

  // Protection ouverte, le tunnel bascule d'abord : le profil n'est retenu que si son serveur répond.
  function utiliser(p: Profil): void {
    const choisir = () => choisirProfil(p.id);
    const fait = `Profil « ${p.nom} » choisi.`;
    if (!situation.tunnel.actif) {
      void agir(choisir, fait);
      return;
    }
    void agirSurLaProtection(async () => {
      await basculerProfil(p.id);
      poserProfils(await choisir());
    }, fait, signaler);
  }

  async function importer(): Promise<void> {
    try {
      const chemins = await choisirFichiers({
        titre: 'Importer une configuration WireGuard',
        filtres: [{ nom: 'Configuration WireGuard', extensions: ['conf'] }],
        plusieurs: true,
      });
      if (chemins.length === 0) return;
      const reponse = await importerProfils(chemins);
      poserProfils(reponse.profils);
      importes = reponse.fichiers;
      const bilan = bilanImport(reponse.fichiers);
      signaler(bilan.texte, bilan.erreur);
    } catch (e) {
      signaler(String(e), true);
    }
  }

  function supprimer(): void {
    const profil = aSupprimer;
    if (!profil) return;
    aSupprimer = null;
    if (modifie?.id === profil.id) modifie = undefined;
    void agir(() => supprimerProfil(profil.id), 'Profil supprimé.');
  }
</script>

<Panneau titre="Profils" accentue>
  {#if carnet.erreur}
    <p class="aide">{carnet.erreur}</p>
  {:else if !carnet.lu}
    <p class="aide">Lecture des profils…</p>
  {:else if carnet.profils.length === 0}
    <p class="aide">Aucun profil. Importe le fichier .conf que te donne ton fournisseur VPN.</p>
  {/if}
  {#each carnet.profils as p (p.id)}
    <div class="rangee">
      <span class="quoi">{p.nom}<small class="code">{p.serveur}{p.ipv6 ? ' · IPv4 et IPv6' : ''}</small></span>
      {#if !p.complet}<Puce ton="alerte" texte="clés à ressaisir" />{/if}
      {#if p.actif}
        <Puce ton="ok" texte="actif" />
      {:else}
        <Bouton genre="discret" petit desactive={situation.occupe} onclick={() => utiliser(p)}>Utiliser</Bouton>
      {/if}
      <Bouton genre="discret" petit onclick={() => (modifie = p)}>Modifier</Bouton>
      <Bouton genre="discret" petit onclick={() => (aSupprimer = p)}>Supprimer</Bouton>
    </div>
  {/each}
  <p class="aide">
    Tes clés restent chiffrées sur ton PC et ne reviennent jamais dans la fenêtre. Le reste d’un profil, serveur
    compris, est lisible dans les réglages de l’appli.
  </p>
  <div class="actions">
    <Bouton genre="discret" onclick={() => (modifie = null)}>Saisie manuelle</Bouton>
    <Bouton genre={modifie === undefined ? 'principal' : 'secondaire'} onclick={() => void importer()}>
      Importer un .conf
    </Bouton>
  </div>
</Panneau>

{#if importes.length > 0}
  <Panneau titre="Dernier import">
    {#each importes as fichier, rang (rang)}
      <div class="rangee">
        <span class="quoi">
          {fichier.fichier}
          {#if fichier.message}<small>{fichier.message}</small>{/if}
          {#each fichier.notes as note (note)}<small>{note}</small>{/each}
        </span>
        <Puce ton={fichier.reussi ? 'ok' : 'alerte'} texte={fichier.reussi ? 'ajouté' : 'refusé'} />
      </div>
    {/each}
    <p class="aide">Ton fichier .conf contient toujours ta clé en clair : supprime-le si tu n’en as plus besoin.</p>
    <div class="actions">
      <Bouton genre="discret" onclick={() => (importes = [])}>Fermer</Bouton>
    </div>
  </Panneau>
{/if}

{#if modifie !== undefined}
  {#key modifie?.id ?? 'neuf'}
    <FormulaireProfil profil={modifie ?? undefined} {signaler} fermer={() => (modifie = undefined)} />
  {/key}
{/if}

{#if aSupprimer}
  <Dialogue titre="Supprimer ce profil ?" fermer={() => (aSupprimer = null)}>
    <p>Le profil « {aSupprimer.nom} » et ses clés seront effacés de ce PC.</p>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (aSupprimer = null)}>Annuler</Bouton>
      <Bouton genre="principal" onclick={supprimer}>Supprimer</Bouton>
    {/snippet}
  </Dialogue>
{/if}
