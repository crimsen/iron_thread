/**
 * In-app update helpers (Windows desktop only for now).
 *
 * Thin wrapper around the Tauri updater plugin. The plugin is only registered in
 * the Windows build, so every call is guarded by
 * {@link isUpdaterSupported}. Plugin modules are imported lazily so tests and
 * the browser/mobile builds never load them.
 *
 * Note: on Windows the installer restarts the app, so nothing runs after
 * {@link installUpdate} resolves there.
 *
 * @file updater.ts
 */
import type { Update } from '@tauri-apps/plugin-updater';
import { isNativeDesktop } from 'src/utils/nativeDesktop';

/**
 * Windows detection for the UI gate, from the webview user agent. The effective
 * gate is the Windows-only capability plus the Windows-only updater configuration.
 */
const isWindows = (): boolean => /Windows/i.test(navigator.userAgent);

/** Whether in-app updates are available on this build (Windows desktop). */
export const isUpdaterSupported = (): boolean => isNativeDesktop() && isWindows();

/**
 * Ask the configured release manifest for a newer stable version.
 * @returns The available update, or `null` when the app is up to date.
 */
export const checkForUpdate = async (): Promise<Update | null> => {
  const { check } = await import('@tauri-apps/plugin-updater');
  return check();
};

/** Download progress in bytes. */
export type UpdateProgress = { downloaded: number; total: number };

/**
 * Download and install an update. Reports byte progress; never restarts the app.
 * @param update - The update returned by {@link checkForUpdate}.
 * @param onProgress - Called with the accumulated download progress.
 */
export const installUpdate = async (
  update: Update,
  onProgress: (progress: UpdateProgress) => void,
): Promise<void> => {
  let downloaded = 0;
  let total = 0;
  // On Windows this never resolves: the plugin hands the installer to the shell and
  // exits the process. The installer restarts the app afterwards (`/R`).
  await update.downloadAndInstall((event) => {
    if (event.event === 'Started') total = event.data.contentLength ?? 0;
    else if (event.event === 'Progress') downloaded += event.data.chunkLength ?? 0;
    onProgress({ downloaded, total });
  });
};
