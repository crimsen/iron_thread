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
    // globales Setup (z. B. vue-i18n für alle Komponenten-Tests)
    setupFiles: ['./vitest.setup.ts'],
  },
  resolve: {
    alias: {
      // Pfad-Aliase, wie in .quasar/tsconfig.json definiert
      src: resolve(import.meta.dirname, 'src'),
      'src/*': resolve(import.meta.dirname, 'src/*'),
      components: resolve(import.meta.dirname, 'src/components'),
      'components/*': resolve(import.meta.dirname, 'src/components/*'),
      layouts: resolve(import.meta.dirname, 'src/layouts'),
      'layouts/*': resolve(import.meta.dirname, 'src/layouts/*'),
      pages: resolve(import.meta.dirname, 'src/pages'),
      'pages/*': resolve(import.meta.dirname, 'src/pages/*'),
      // Quasar CLI wrapper helpers (boot/router/store files import from here)
      '#q-app': resolve(import.meta.dirname, 'node_modules/@quasar/app-vite/exports/wrappers.js'),
    },
  },
});
