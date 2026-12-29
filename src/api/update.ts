import { invoke } from '@tauri-apps/api/core';

/** A newer release announced by the static manifest (non-Windows hint only). */
export interface UpdateHint {
  version: string;
  /** Plain-text release notes; never HTML. */
  notes: string | null;
}

/**
 * Fixed download page for platforms without the in-app updater. Deliberately a
 * constant — never read from the manifest, so a tampered manifest cannot redirect
 * the user to a phishing site.
 */
export const DOWNLOAD_URL = 'https://github.com/crimsen/iron_thread/releases';

/** Ask the backend whether a newer version exists (Windows-only updater omitted). */
export const checkUpdateHint = (): Promise<UpdateHint | null> =>
  invoke<UpdateHint | null>('check_update_hint');
