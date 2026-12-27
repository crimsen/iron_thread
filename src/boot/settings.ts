import { defineBoot } from '#q-app';
import { useSettingsStore, DEFAULT_SETTINGS, applySettings } from 'src/stores/settingsStore';
import { loadSettings } from 'src/utils/settings';
import { applySystemBarIcons } from 'src/utils/systemBars';
import { applyOrientation } from 'src/utils/orientation';

/**
 * Load persisted settings at startup and apply theme + language before the UI shows.
 */
export default defineBoot(async ({ app }) => {
  let saved = {};
  try {
    saved = await loadSettings();
  } catch {
    saved = {};
  }

  let theme = DEFAULT_SETTINGS.theme;
  let locale = DEFAULT_SETTINGS.locale;
  const settings = useSettingsStore();
  applySettings({ ...DEFAULT_SETTINGS, ...saved });
  theme = settings.theme;
  locale = settings.locale;

  const $q = app.config.globalProperties.$q as
    | { dark: { set: (v: boolean | 'auto') => void } }
    | undefined;
  $q?.dark.set(theme === 'dark' ? true : theme === 'light' ? false : 'auto');

  // Match the system bar icons to the theme (edge-to-edge).
  void applySystemBarIcons(theme);

  // Apply the saved screen orientation (mobile only, best-effort).
  void applyOrientation(settings.orientation);

  // `$i18n.locale` is a plain string in legacy API and a ref in composition API,
  // depending on the vue-i18n build — handle both without throwing.
  try {
    const i18n = app.config.globalProperties.$i18n as
      | { locale: string | { value: string } }
      | undefined;
    if (i18n) {
      if (typeof i18n.locale === 'string') {
        i18n.locale = locale;
      } else if (i18n.locale && typeof i18n.locale === 'object') {
        i18n.locale.value = locale;
      }
    }
  } catch (e) {
    console.warn('settings boot: could not apply locale', e);
  }
});
