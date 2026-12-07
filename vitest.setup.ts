/**
 * Globales Vitest-Setup.
 *
 * Stellt die vue-i18n-Instanz (Standard: Deutsch) für alle Komponenten-Tests
 * bereit, damit `useI18n()`/`t()` in gemounteten Komponenten funktioniert.
 */
import { config } from '@vue/test-utils';
import type { Plugin } from 'vue';
import { createI18n } from 'vue-i18n';
import de from './src/i18n/de';
import enUS from './src/i18n/en-US';

const i18n = createI18n({
  legacy: false,
  locale: 'de',
  fallbackLocale: 'en-US',
  messages: { de, 'en-US': enUS },
});

config.global.plugins = [i18n as unknown as Plugin];
