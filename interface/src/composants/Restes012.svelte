<!-- Ce que la 0.12 a laissé hors du dossier de données (voir appli\src\ancienne.rs). Rien s'il n'en reste rien. -->
<script lang="ts">
  import { Bouton, Panneau, messageErreur } from 'aria-interface';
  import { onMount } from 'svelte';
  import { etatAncienneVersion, retirerAncienneVersion } from '../api';
  import { proposerLaReprise } from '../situation.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();
  let presente = $state(false);
  let enCours = $state(false);

  async function relire() {
    try {
      presente = await etatAncienneVersion();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  onMount(() => void relire());

  async function retirer() {
    enCours = true;
    proposerLaReprise();
    try {
      const faits = await retirerAncienneVersion();
      signaler(faits.length > 0 ? `${faits.join(' ; ')}.` : 'Rien à retirer.');
    } catch (e) {
      signaler(messageErreur(e), true);
    } finally {
      enCours = false;
      await relire();
    }
  }
</script>

{#if presente}
  <Panneau titre="Restes de la version 0.12">
    <p class="aide">
      La 0.12 gardait sa propre copie, son résolveur et ses clés dans Windows, et pouvait se lancer à l’ouverture de
      ta session. Les retirer peut demander ton accord à Windows. Tes données ne bougent pas.
    </p>
    <div class="actions">
      <Bouton desactive={enCours} onclick={retirer}>Retirer la 0.12</Bouton>
    </div>
  </Panneau>
{/if}
