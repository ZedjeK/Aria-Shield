<!--
  La fenêtre d'Aria Shield : le socle (Fenetre) apporte le menu latéral, le décor, la barre de titre, le bandeau
  de mise à jour, le Journal et les Paramètres ; l'appli donne son logo, ses pages, ses pastilles d'état, ses réglages
  et le motif de son fond.
-->
<script lang="ts">
  import { Fenetre, type Famille } from 'aria-interface';
  import SuiviFond from './composants/SuiviFond.svelte';
  import { motifCouloirs } from './couloirs';
  import { onMount } from 'svelte';
  import { reglageFond } from './fond.svelte';
  import logo from './logo.svg';
  import Accueil from './pages/Accueil.svelte';
  import Fantome from './pages/Fantome.svelte';
  import ReglagesShield from './pages/ReglagesShield.svelte';
  import Resolveur from './pages/Resolveur.svelte';
  import Tests from './pages/Tests.svelte';
  import Vpn from './pages/Vpn.svelte';
  import { pastillesDuNiveau } from './protection';
  import { relire, reprendre, situation } from './situation.svelte';
  import { chercherAuLancement } from './tor.svelte';

  const familles: Famille[] = [
    {
      titre: 'Protection',
      pages: [
        { id: 'accueil', titre: 'Accueil' },
        { id: 'resolveur', titre: 'Résolveur DNS' },
        { id: 'vpn', titre: 'VPN' },
        { id: 'fantome', titre: 'Mode Fantôme' },
      ],
    },
    { titre: 'Contrôle', pages: [{ id: 'tests', titre: 'Tests' }] },
  ];

  const motif = motifCouloirs(() => ({ niveau: situation.niveau, ...reglageFond }));
  const pastilles = $derived(pastillesDuNiveau(situation.niveau));

  // L'état vient du processus élevé : relu toutes les deux secondes tant que la fenêtre se voit.
  onMount(() => {
    void reprendre();
    void chercherAuLancement();
    void relire();
    const minuterie = setInterval(() => {
      if (!document.hidden) void relire();
    }, 2000);
    return () => clearInterval(minuterie);
  });
</script>

<Fenetre {logo} {familles} {pastilles} {motif}>
  {#snippet contenu(page, outils)}
    <SuiviFond {outils} />
    {#if page === 'accueil'}
      <Accueil identite={outils.identite} signaler={outils.signaler} ouvrir={(id) => void outils.ouvrir(id)} />
    {:else if page === 'resolveur'}
      <Resolveur signaler={outils.signaler} />
    {:else if page === 'vpn'}
      <Vpn signaler={outils.signaler} />
    {:else if page === 'fantome'}
      <Fantome signaler={outils.signaler} />
    {:else if page === 'tests'}
      <Tests signaler={outils.signaler} />
    {/if}
  {/snippet}
  {#snippet parametres(reglages)}
    <ReglagesShield {reglages} />
  {/snippet}
</Fenetre>
