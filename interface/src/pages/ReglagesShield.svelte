<!-- Les réglages propres à Aria Shield, dans la page Paramètres du socle : la clé « appli » de reglages.json. -->
<script lang="ts">
  import { Panneau, type ReglagesAppli } from 'aria-interface';
  import { appliquerVerrou, enregistrerVerrou } from '../api';
  import { situation } from '../situation.svelte';

  let { reglages }: { reglages: ReglagesAppli } = $props();

  // Absents du fichier : les valeurs par défaut de la 0.12 (réactivation oui, verrou non).
  const reprise = $derived(reglages.lire('reprise') !== false);
  let verrouChoisi = $state<boolean | null>(null);
  const verrou = $derived(verrouChoisi ?? reglages.lire('verrouDemarrage') === true);
  let refus = $state('');

  async function regler(oui: boolean): Promise<void> {
    refus = '';
    try {
      verrouChoisi = (await enregistrerVerrou(oui)).verrouDemarrage;
      // Le processus élevé n'est sollicité que s'il y a quelque chose à poser ou à retirer maintenant.
      if (situation.tunnel.actif || situation.tunnel.verrou) await appliquerVerrou();
    } catch (e) {
      verrouChoisi = reglages.lire('verrouDemarrage') === true;
      refus = String(e);
    }
  }

  function reprendreOuNon(oui: boolean): void {
    reglages.ecrire('reprise', oui);
    // Sans reprise, le verrou laisserait le PC coupé au redémarrage.
    if (!oui && verrou) void regler(false);
  }
</script>

<Panneau titre="Protection">
  <label class="case">
    <input type="checkbox" checked={reprise} onchange={(e) => reprendreOuNon(e.currentTarget.checked)} />
    <span>Réactiver ma dernière protection au lancement</span>
  </label>
  <label class="case">
    <input type="checkbox" checked={verrou} onchange={(e) => void regler(e.currentTarget.checked)} />
    <span>
      Verrou au démarrage : rien ne sort avant que la protection soit remontée
      <span class="aide">(secours : Aria-Shield.exe --deverrouiller)</span>
    </span>
  </label>
  {#if refus}<p class="aide">{refus}</p>{/if}
</Panneau>
