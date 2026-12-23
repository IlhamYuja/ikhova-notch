import { defineConfig } from 'vite';
import { svelte, vitePreprocess } from '@sveltejs/vite-plugin-svelte';

// Frontend berada di ui/; hasil build ke ui/dist (dibaca tauri.conf.json).
export default defineConfig({
  root: 'ui',
  plugins: [svelte({ configFile: false, preprocess: vitePreprocess() })],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: '127.0.0.1',
  },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    // WebView2 berbasis Chromium terbaru.
    target: 'chrome120',
    sourcemap: false,
  },
});
