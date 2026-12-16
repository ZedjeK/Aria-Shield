<!--
  Module « Échanges entre applis » : une autre appli demande une action. Le dialogue dit qui demande (son nom n'est
  pas prouvé), quoi, avec quelles données ; « Refuser » ou « Accepter ». Sans réponse en une minute, le socle refuse
  de lui-même et le dialogue se ferme. Posé par Fenetre.svelte quand le module est activé.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ecouterEchanges, messageErreur, repondreEchange } from '../api';
  import type { DemandeAccord } from '../api';
  import ASavoir from '../composants/ASavoir.svelte';
  import Bouton from '../composants/Bouton.svelte';
  import Dialogue from '../composants/Dialogue.svelte';
  import Panneau from '../composants/Panneau.svelte';

  /** Les demandes en attente, la plus ancienne d'abord : une à la fois à l'écran. */
  let demandes = $state<DemandeAccord[]>([]);
  const demande = $derived(demandes[0]);
  let etat = $state('');

  async function repondre(accepte: boolean) {
    if (!demande) return;
    const numero = demande.numero;
    try {
      await repondreEchange(numero, accepte);
    } catch (e) {
      etat = messageErreur(e);
    }
    demandes = demandes.filter((d) => d.numero !== numero);
  }

  onMount(() => {
    const arrets = [
      ecouterEchanges('echange-a-accepter', (d: DemandeAccord) => {
        etat = '';
        demandes = [...demandes, d];
      }),
      // Traitée ailleurs ou refusée faute de réponse à temps : le dialogue se ferme.
      ecouterEchanges('echange-traite', (numero: number) => {
        demandes = demandes.filter((d) => d.numero !== numero);
      }),
    ];
    return () => arrets.forEach((a) => void a.then((f) => f()));
  });
</script>

{#if demande}
  <Dialogue titre="Une autre appli demande une action" fermer={() => void repondre(false)}>
    <ASavoir>
      La demande dit venir de <strong>{demande.appelant}</strong> : c'est ce qu'elle annonce, rien ne le prouve. Refuse
      si tu n'attendais pas cette demande.
    </ASavoir>

    <Panneau titre={demande.description} accentue>
      <pre class="code">{demande.details}</pre>
    </Panneau>

    {#snippet pied()}
      <p class="etat" role="status">{etat}</p>
      <Bouton genre="discret" onclick={() => repondre(false)}>Refuser</Bouton>
      <Bouton genre="principal" onclick={() => repondre(true)}>Accepter</Bouton>
    {/snippet}
  </Dialogue>
{/if}

<style>
  pre {
    margin: 0;
    max-height: 240px;
    overflow: auto;
    font-family: var(--police-code);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .etat {
    flex: 1;
    min-height: 1.5em;
    color: var(--rouge);
  }
</style>
