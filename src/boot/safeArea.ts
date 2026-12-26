import { defineBoot } from '#q-app';
import { Platform } from 'quasar';

type Insets = { top: number; bottom: number; left: number; right: number };

/**
 * Enable Quasar's safe-area handling and, on Android, feed it the real insets.
 *
 * Quasar only adds `q-safe-area-padding` / `q-ios-padding` to `<body>` when it detects
 * Cordova/Capacitor — which is false in a Tauri app. Without the class, Quasar's
 * safe-area rules for dialogs, notifications, fullscreen and the header never activate.
 *
 * On top of that, Android's WebView returns `0` for `env(safe-area-inset-*)` (the feature
 * is not supported there), so we read the real insets from the native plugin and expose
 * them as CSS variables. Quasar and `app.scss` consume them via
 * `var(--safe-area-inset-*, env(safe-area-inset-*, 0px))`. On iOS and the web `env()`
 * works natively, so nothing is set there and that fallback applies.
 */
export default defineBoot(async () => {
  if (Platform.is.ios) {
    document.body.classList.add('q-ios-padding');
    return;
  }
  if (!Platform.is.android) return;

  document.body.classList.add('q-safe-area-padding');

  const apply = async () => {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const insets = await invoke<Insets>('plugin:system-bars|get_insets');
      const style = document.documentElement.style;
      style.setProperty('--safe-area-inset-top', `${insets.top}px`);
      style.setProperty('--safe-area-inset-bottom', `${insets.bottom}px`);
      style.setProperty('--safe-area-inset-left', `${insets.left}px`);
      style.setProperty('--safe-area-inset-right', `${insets.right}px`);
      // Quasar's own `.fullscreen` padding rules consume these variable names.
      style.setProperty('--q-safe-area-inset-top', `${insets.top}px`);
      style.setProperty('--q-safe-area-inset-bottom', `${insets.bottom}px`);
      style.setProperty('--q-safe-area-inset-left', `${insets.left}px`);
      style.setProperty('--q-safe-area-inset-right', `${insets.right}px`);
    } catch (e) {
      console.warn('safeArea boot: could not read native insets', e);
    }
  };

  await apply();
  // Insets change on rotation / when the soft keyboard opens.
  window.addEventListener('resize', () => void apply());
});
