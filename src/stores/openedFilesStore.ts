import { reactive } from 'vue';

/**
 * PDFs received from an OS handoff (browser "open with", file manager, share) that
 * are staged on disk but not yet assigned to a pattern.
 *
 * Deliberately a plain reactive singleton (not Pinia) so it is available in the boot
 * file and tests without an active Pinia instance — mirroring `settingsStore`.
 */
export interface OpenedFiles {
  /** Absolute staged paths still waiting to be assigned. */
  pending: string[];
  /** Set once the user chose "New pattern", so the choice dialog stops showing. */
  handoff: boolean;
}

export const openedFilesState = reactive<OpenedFiles>({ pending: [], handoff: false });

/** Access the store (drop-in accessor). */
export const useOpenedFilesStore = (): OpenedFiles => openedFilesState;

/** Queue staged paths, ignoring entries already present. */
export const addOpenedFiles = (paths: string[]): void => {
  for (const path of paths) {
    if (!openedFilesState.pending.includes(path)) openedFilesState.pending.push(path);
  }
};

/** Drop every staged entry (after assignment, handoff or cancel). */
export const clearOpenedFiles = (): void => {
  openedFilesState.pending = [];
  openedFilesState.handoff = false;
};
