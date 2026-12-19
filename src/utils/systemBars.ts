import type { ThemeMode } from 'src/stores/settingsStore';

/**
 * Update the system bar icon appearance to match the app theme so the status and
 * navigation bar icons stay readable on the edge-to-edge (transparent) bars.
 *
 * Best-effort: it is a no-op on desktop/web (the plugin command rejects there).
 */
export const applySystemBarIcons = async (theme: ThemeMode): Promise<void> => {
  try {
    const dark =
      theme === 'dark' ||
      (theme === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);
    const { invoke } = await import('@tauri-apps/api/core');
    // `light: true` draws dark icons (for light backgrounds).
    await invoke('plugin:system-bars|set_light_icons', { light: !dark });
  } catch (e) {
    console.warn('applySystemBarIcons: could not set system bar icons', e);
  }
};
