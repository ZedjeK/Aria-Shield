<!-- Le verdict d'une ligne : bon, à surveiller, ou pas encore mesuré. Le mot porte le sens, la couleur l'appuie. -->
<script lang="ts">
  interface Props {
    ton?: 'ok' | 'alerte' | 'attente';
    texte: string;
  }

  let { ton = 'attente', texte }: Props = $props();
</script>

<span class={['puce', ton]}>{texte}</span>

<style>
  .puce {
    padding: 1px 10px;
    border: 1px solid var(--ligne);
    color: var(--texte-2);
    font-family: var(--police-code);
    font-size: 12px;
  }

  .ok {
    border-color: var(--cyan);
    color: var(--cyan);
  }

  .alerte {
    border-color: var(--ambre);
    color: var(--ambre);
  }
</style>
