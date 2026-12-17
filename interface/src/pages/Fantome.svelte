<!-- Le mode Fantôme : Tor Browser, et comment s'en servir sans se faire reconnaître. -->
<script lang="ts">
  import { Bouton, Panneau } from 'aria-interface';
  import Exemple from '../composants/Exemple.svelte';
  import Puce from '../composants/Puce.svelte';
  import { PAS_ENCORE } from '../factice.svelte';
  import { situation } from '../situation.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();
  const protege = $derived(situation.niveau === 'discret');
  const pasEncore = () => signaler(PAS_ENCORE);
</script>

<h1>Mode Fantôme</h1>
<p class="sous-titre">Tor Browser fait rebondir ta navigation sur trois relais : aucun site ne peut la relier à ton IP.</p>
<Exemple />

<div class="deux">
  <Panneau titre="Tor Browser" accentue>
    <p class="aide">Version 15.0.24, extraite au premier lancement. Les mises à jour sont proposées, jamais imposées.</p>
    <div class="actions">
      <Bouton genre="discret" onclick={pasEncore}>Vérifier les mises à jour</Bouton>
      <Bouton genre="principal" onclick={pasEncore}>Lancer Tor Browser</Bouton>
    </div>
  </Panneau>
  <Panneau titre="Pour bien l’utiliser">
    <div class="rangee">
      <span class="quoi">
        Mode Discret actif
        <small>{protege ? 'Ton FAI ne voit même pas Tor' : 'Recommandé : sinon ton FAI voit que tu utilises Tor'}</small>
      </span>
      <Puce ton={protege ? 'ok' : 'alerte'} texte={protege ? 'oui' : 'non'} />
    </div>
    <div class="rangee">
      <span class="quoi">Lancé sans droits administrateur<small>Jamais en administrateur</small></span>
      <Puce ton="ok" texte="oui" />
    </div>
    <p class="aide">
      Seul ce que tu fais dans Tor Browser est anonyme. N’y connecte pas tes comptes, n’y installe pas d’extensions et
      n’agrandis pas la fenêtre : ce sont les trois façons classiques de se faire reconnaître.
    </p>
  </Panneau>
</div>
