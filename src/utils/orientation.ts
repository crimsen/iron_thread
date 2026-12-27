import { Platform } from 'quasar';
import { isTauri } from '@tauri-apps/api/core';
import type { Orientation } from 'src/stores/settingsStore';

/**
 * Whether the runtime can lock the screen orientation: the native orientation
 * plugin only exists in the Tauri iOS/Android app — not on desktop Tauri, and
 * not in an ordinary browser (even a mobile one).
 */
export const supportsOrientation = (): boolean =>
  isTauri() && (Platform.is.ios || Platform.is.android);

/**
 * Lock or free the screen orientation on mobile.
 *
 * No-op outside the native mobile app, where the plugin command would reject.
 */
export const applyOrientation = async (mode: Orientation): Promise<void> => {
  if (!supportsOrientation()) return;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('plugin:orientation|set_orientation', { mode });
  } catch (e) {
    console.warn('applyOrientation: could not set orientation', e);
  }
};
