import type { Orientation } from 'src/stores/settingsStore';

/**
 * Lock or free the screen orientation on mobile.
 *
 * Best-effort: it is a no-op on desktop/web (the plugin command rejects there).
 */
export const applyOrientation = async (mode: Orientation): Promise<void> => {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('plugin:orientation|set_orientation', { mode });
  } catch (e) {
    console.warn('applyOrientation: could not set orientation', e);
  }
};
