<!--
  Fond animé : la zone principale seulement, jamais sous le menu latéral ; les panneaux, opaques, passent dessus.
  Les règles (coupé, en pause, durée, nombre d'éléments, tirages, trajet) sont dans fond.ts, les mêmes pour tous les
  motifs. Ce composant tient la boucle d'animation et appelle le motif pour chaque élément : celui de l'appli (prop
  `motif`), qui dit ce qu'elle fait, ou à défaut des points qui traversent la zone.
-->
<script lang="ts">
  import { ecouter, fenetreAffichee, type ReglagesFond } from '../api';
  import {
    dessinerPassage,
    dureePassage,
    imageADessiner,
    modeFond,
    motifParDefaut,
    tirage,
    tirerElement,
    type ElementTire,
    type MotifFond,
  } from '../fond';

  interface Props {
    reglages: ReglagesFond;
    /** Le motif de l'appli ; sans lui, le motif par défaut. */
    motif?: MotifFond | undefined;
  }

  let { reglages, motif }: Props = $props();

  const moinsAnimations = matchMedia('(prefers-reduced-motion: reduce)');
  let toile = $state<HTMLCanvasElement | undefined>();
  let pageVisible = $state(!document.hidden);
  /** Ce que dit le cœur : WebView2 garde `document.hidden` à faux quand la fenêtre est réduite. */
  let fenetreVisible = $state(true);
  let animations = $state(!moinsAnimations.matches);
  const mode = $derived(modeFond(reglages, pageVisible && fenetreVisible, animations));

  // Fenêtre réduite, rangée dans l'icône ou ramenée : le cœur le dit (événement « visibilite »). Une réponse qui
  // n'est pas un booléen (hors de l'appli, banc de rendu) laisse le fond tourner.
  $effect(() => {
    void fenetreAffichee()
      .then((affichee) => (fenetreVisible = affichee !== false))
      .catch(() => {});
    const arret = ecouter<boolean>('visibilite', (affichee) => (fenetreVisible = affichee !== false));
    return () => void arret.then((f) => f());
  });

  // Windows qui change de réglage, fenêtre cachée ou réduite : le fond suit, sans redémarrer l'appli.
  $effect(() => {
    const surMouvement = () => (animations = !moinsAnimations.matches);
    const surVisibilite = () => (pageVisible = !document.hidden);
    moinsAnimations.addEventListener('change', surMouvement);
    document.addEventListener('visibilitychange', surVisibilite);
    return () => {
      moinsAnimations.removeEventListener('change', surMouvement);
      document.removeEventListener('visibilitychange', surVisibilite);
    };
  });

  $effect(() => {
    const canvas = toile;
    const contexte = canvas?.getContext('2d');
    if (!canvas || !contexte) return;
    if (mode !== 'actif') {
      contexte.clearRect(0, 0, canvas.width, canvas.height);
      return;
    }

    const style = getComputedStyle(canvas);
    const couleurs = {
      cyan: style.getPropertyValue('--cyan').trim(),
      bleu: style.getPropertyValue('--bleu').trim(),
    };
    const duree = dureePassage(reglages.vitesse);
    const fond = { ...reglages };
    const dessinerElement = motif ?? motifParDefaut;

    const nouveauPassage = (): ElementTire[] => Array.from({ length: tirage(fond) }, () => tirerElement());

    let elements = nouveauPassage();
    let debut = performance.now();
    let image = 0;
    let derniere = -Infinity;

    const dessiner = (maintenant: number) => {
      // 30 images par seconde suffisent à un décor : entre deux, on attend la suivante sans rien dessiner.
      if (!imageADessiner(maintenant, derniere)) {
        image = requestAnimationFrame(dessiner);
        return;
      }
      derniere = maintenant;
      const ratio = window.devicePixelRatio || 1;
      const largeur = Math.round(canvas.clientWidth * ratio);
      const hauteur = Math.round(canvas.clientHeight * ratio);
      if (canvas.width !== largeur || canvas.height !== hauteur) {
        canvas.width = largeur;
        canvas.height = hauteur;
      }
      let t = (maintenant - debut) / duree;
      if (t >= 1) {
        elements = nouveauPassage();
        debut = maintenant;
        t = 0;
      }
      contexte.clearRect(0, 0, largeur, hauteur);
      try {
        dessinerPassage(contexte, elements, t, { largeur, hauteur, ratio }, couleurs, dessinerElement);
      } catch (e) {
        // Un motif qui échoue échouerait à chaque image : le fond s'arrête et le dit une fois.
        console.error("Fond animé : le motif a échoué, le fond s'arrête.", e);
        contexte.clearRect(0, 0, largeur, hauteur);
        return;
      }
      image = requestAnimationFrame(dessiner);
    };

    image = requestAnimationFrame(dessiner);
    return () => cancelAnimationFrame(image);
  });
</script>

<canvas bind:this={toile} class="fond" aria-hidden="true"></canvas>

<style>
  .fond {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    z-index: 0;
    pointer-events: none;
  }
</style>
