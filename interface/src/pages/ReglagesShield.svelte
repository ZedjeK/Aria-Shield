<!-- Les réglages propres à Aria Shield, dans la page Paramètres du socle : la clé « appli » de reglages.json. -->
<script lang="ts">
  import { Panneau, type ReglagesAppli } from 'aria-interface';

  let { reglages }: { reglages: ReglagesAppli } = $props();

  // Absents du fichier : les valeurs par défaut de la 0.12 (réactivation oui, verrou non).
  const reprise = $derived(reglages.lire('reprise') !== false);
  const verrou = $derived(reglages.lire('verrouDemarrage') === true);
</script>

<Panneau titre="Protection">
  <label class="case">
    <input type="checkbox" checked={reprise} onchange={(e) => reglages.ecrire('reprise', e.currentTarget.checked)} />
    <span>Réactiver ma dernière protection au lancement</span>
  </label>
  <label class="case">
    <input type="checkbox" checked={verrou} disabled />
    <span>
      Verrou au démarrage : rien ne sort avant que la protection soit remontée
      <span class="aide">(arrive avec le résolveur)</span>
    </span>
  </label>
</Panneau>
