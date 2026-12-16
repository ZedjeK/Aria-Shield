<!--
  Le logo de l'appli dans le menu latéral. L'appli le donne : interface/src/logo.svg, la mini-cartouche (docs/icone.svg)
  écrite par tools/icone.ps1 avec l'icône Windows. Elle se change par docs/symbole.svg, jamais à la main (décision 0016).
-->
<script lang="ts">
  interface Props {
    /** L'adresse du logo, telle que Vite la donne (`import logo from './logo.svg'`). */
    logo: string;
    taille?: number;
  }

  let { logo, taille = 44 }: Props = $props();
</script>

<!-- Dans le menu latéral, le logo sert aussi de poignée pour déplacer la fenêtre. -->
<img src={logo} width={taille} height={taille} alt="" draggable="false" data-tauri-drag-region />

<style>
  img {
    display: block;
    flex: none;
  }
</style>
