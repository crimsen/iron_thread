import { invoke } from '@tauri-apps/api/core';

/**
 * Save the debug log bundle to a user-chosen file via the native save dialog.
 *
 * Desktop only: the backend shows the "Save as" dialog and writes the archive
 * there without overwriting an existing file.
 * @returns The saved path, or `null` when the dialog was cancelled.
 */
export const saveDebugLogsToFile = async (): Promise<string | null> =>
  // `userAgent` gives the backend the technical device/OS detail without a new plugin.
  invoke<string | null>('save_debug_logs', { userAgent: navigator.userAgent });
