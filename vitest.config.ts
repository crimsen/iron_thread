/**
 * Vitest-Konfiguration für das Iron-Thread-Projekt.
 * 
 * Verwendet `happy-dom` als DOM-Umgebung für Vue-Komponententests
 * und konfiguriert die Pfad-Aliase analog zur tsconfig.
 */
import { defineConfig } from 'vitest/config';
import vue from '@vitejs/plugin-vue';
import { resolve } from 'path';

export default defineConfig({
  // Vue-Plugin für .vue-Dateien in Tests
  plugins: [vue()],
  test: {
    // happy-dom als DOM-Umgebung (leichter als jsdom)
    environment: 'happy-dom',
    // globale Test-Utilities (describe, it, expect) ohne Import verfügbar
    globals: true,
  },
  resolve: {
    alias: {
      // Pfad-Aliase, wie in .quasar/tsconfig.json definiert
      src: resolve(__dirname, 'src'),
      'src/*': resolve(__dirname, 'src/*'),
      components: resolve(__dirname, 'src/components'),
      'components/*': resolve(__dirname, 'src/components/*'),
      layouts: resolve(__dirname, 'src/layouts'),
      'layouts/*': resolve(__dirname, 'src/layouts/*'),
      pages: resolve(__dirname, 'src/pages'),
      'pages/*': resolve(__dirname, 'src/pages/*'),
    },
  },
});