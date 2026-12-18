<!-- La saisie d'un profil, neuf ou à modifier. Les clés partent vers l'appli et n'en reviennent jamais. -->
<script lang="ts">
  import { Bouton, Panneau } from 'aria-interface';
  import { untrack } from 'svelte';
  import { enregistrerProfil, type Profil, type Refus, type Saisie } from '../api';
  import { poserProfils } from '../carnet.svelte';
  import { saisieDe } from '../profils';

  interface Props {
    /** Le profil à modifier ; absent pour un nouveau. */
    profil?: Profil | undefined;
    signaler: (texte: string, erreur?: boolean) => void;
    fermer: () => void;
  }

  let { profil = undefined, signaler, fermer }: Props = $props();

  // Recopié une fois : le formulaire ne suit pas le carnet pendant la frappe. La page le recrée d'un profil à l'autre.
  let saisie = $state<Saisie>(untrack(() => saisieDe(profil)));
  let refus = $state<Refus>({});
  let envoi = $state(false);

  const champs: { nom: keyof Saisie; titre: string; secret?: boolean; exemple?: string }[] = [
    { nom: 'nom', titre: 'Nom du profil', exemple: 'Mon VPN' },
    { nom: 'clePrivee', titre: 'Clé privée (PrivateKey)', secret: true },
    { nom: 'adresses', titre: 'Adresses (Address)', exemple: '10.2.0.2/32' },
    { nom: 'clePublique', titre: 'Clé publique du serveur (PublicKey)' },
    { nom: 'clePartagee', titre: 'Clé partagée (PresharedKey, facultative)', secret: true },
    { nom: 'serveur', titre: 'Point d’accès (Endpoint)', exemple: '203.0.113.10:51820' },
    { nom: 'entretien', titre: 'Keepalive (secondes)', exemple: '25' },
  ];

  function indication(champ: (typeof champs)[number]): string {
    if (profil?.complet && champ.nom === 'clePrivee') return 'vide : la clé enregistrée reste';
    if (profil?.complet && profil.clePartagee && champ.nom === 'clePartagee') return 'vide : la clé enregistrée reste';
    return champ.exemple ?? '';
  }

  async function enregistrer(evenement: SubmitEvent): Promise<void> {
    evenement.preventDefault();
    envoi = true;
    try {
      const reponse = await enregistrerProfil(profil?.id ?? null, $state.snapshot(saisie));
      refus = reponse.erreurs;
      poserProfils(reponse.profils);
      if (Object.keys(reponse.erreurs).length > 0) {
        signaler('Certains champs sont à corriger.', true);
        return;
      }
      signaler('Profil enregistré.');
      fermer();
    } catch (e) {
      signaler(String(e), true);
    } finally {
      envoi = false;
    }
  }
</script>

<Panneau titre={profil ? `Modifier « ${profil.nom} »` : 'Nouveau profil'}>
  <form onsubmit={enregistrer}>
    {#each champs as champ (champ.nom)}
      <label>
        {champ.titre}
        <input
          type={champ.secret ? 'password' : 'text'}
          autocomplete="off"
          spellcheck="false"
          maxlength="1000"
          placeholder={indication(champ)}
          aria-invalid={refus[champ.nom] ? 'true' : 'false'}
          bind:value={saisie[champ.nom]}
        />
        {#if refus[champ.nom]}<span class="refus">{refus[champ.nom]}</span>{/if}
      </label>
    {/each}
    <div class="actions">
      <Bouton genre="discret" onclick={fermer}>Annuler</Bouton>
      <Bouton genre="principal" type="submit" desactive={envoi}>Enregistrer</Bouton>
    </div>
  </form>
</Panneau>

<style>
  form {
    display: grid;
    gap: 10px;
  }

  label {
    display: grid;
    gap: 3px;
  }

  input[aria-invalid='true'] {
    border-color: var(--ambre);
  }

  .refus {
    color: var(--ambre);
  }
</style>
