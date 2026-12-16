// Banc de rendu du socle : compile l'appli d'essai de rendu/ dans rendu/dist, que verifier.mjs photographie.
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

export default defineConfig({
  root: import.meta.dirname,
  base: './',
  plugins: [svelte()],
  build: { outDir: 'dist', emptyOutDir: true, target: 'chrome120', assetsInlineLimit: 0 },
  logLevel: 'warn',
});
