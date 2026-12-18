<!--
  Tient les réglages du fond à jour pour son décor : le socle ne les lui donne pas. Rien ne s'affiche. Un changement
  fait dans les Paramètres s'applique au retour sur une page de l'appli.
-->
<script lang="ts">
  import type { Outils } from 'aria-interface';
  import { reglageFond } from '../fond.svelte';

  let { outils }: { outils: Outils } = $props();

  $effect(() => {
    const fond = outils.reglages?.fond;
    if (fond) Object.assign(reglageFond, { vitesse: fond.vitesse, minimum: fond.minimum, maximum: fond.maximum });
  });
</script>
