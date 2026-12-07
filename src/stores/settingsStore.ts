import { reactive } from 'vue';

/** App theme preference. */
export type ThemeMode = 'light' | 'dark' | 'system';
/** Length dimension unit. */
export type LengthUnit = 'm' | 'cm' | 'in';
/** Currency code. */
export type Currency = 'EUR' | 'USD' | 'GBP' | 'CHF';

export interface AppSettings {
  theme: ThemeMode;
  locale: 'de' | 'en-US';
  lengthUnit: LengthUnit;
  widthUnit: LengthUnit;
  currency: Currency;
  /** Automatically delete hidden fabrics that are no longer used by any project. */
  autoDeleteUnusedFabrics: boolean;
}

/** Defaults used when no settings were saved yet. */
export const DEFAULT_SETTINGS: AppSettings = {
  theme: 'system',
  locale: 'de',
  lengthUnit: 'm',
  widthUnit: 'm',
  currency: 'EUR',
  autoDeleteUnusedFabrics: true,
};

/**
 * Global, reactive app settings (theme, language, units, currency).
 *
 * Deliberately a plain reactive singleton (not a Pinia store) so it is available
 * everywhere — including boot files and tests — without an active Pinia instance.
 * Persisting (Tauri store) and applying (`$q.dark`, i18n locale) happen in
 * `src/boot/settings.ts` and on the settings page.
 */
export const settingsState = reactive<AppSettings>({ ...DEFAULT_SETTINGS });

/** Access the settings (drop-in for the former Pinia store getter). */
export const useSettingsStore = (): AppSettings => settingsState;

/** Merge a partial update into the settings. */
export const applySettings = (patch: Partial<AppSettings>): void => {
  Object.assign(settingsState, patch);
};
