/**
 * Persist app settings to the Tauri store (`settings.json`).
 *
 * All functions are best-effort: outside a Tauri runtime (e.g. tests) the plugin
 * is unavailable and the calls resolve to no-ops / empty defaults.
 */
import type { AppSettings } from 'src/stores/settingsStore';

const FILE = 'settings.json';
const KEY = 'app';

/** Load persisted settings (empty object when none/in no Tauri runtime). */
export const loadSettings = async (): Promise<Partial<AppSettings>> => {
  try {
    const { load } = await import('@tauri-apps/plugin-store');
    const store = await load(FILE, { defaults: {}, autoSave: true });
    return (await store.get<Partial<AppSettings>>(KEY)) ?? {};
  } catch (e) {
    console.warn('loadSettings: could not read settings', e);
    return {};
  }
};

/** Persist the given settings. */
export const saveSettings = async (settings: AppSettings): Promise<void> => {
  try {
    const { load } = await import('@tauri-apps/plugin-store');
    const store = await load(FILE, { defaults: {}, autoSave: true });
    await store.set(KEY, settings);
    await store.save();
  } catch (e) {
    console.warn('saveSettings: could not write settings', e);
  }
};
