import { reactive } from 'vue';
import type { StagedPdf } from 'src/utils';

/**
 * PDFs received from an OS handoff (browser "open with", file manager, share) that
 * are staged on disk but not yet assigned to a pattern or knowledge entry.
 *
 * Deliberately a plain reactive singleton (not Pinia) so it is available in the boot
 * file and tests without an active Pinia instance — mirroring `settingsStore`.
 */
export interface OpenedFiles {
  /** Staged PDFs (path + original name hint) still waiting to be assigned. */
  pending: StagedPdf[];
  /** Set once the user chose "New pattern", so the choice dialog stops showing. */
  handoff: boolean;
}

export const openedFilesState = reactive<OpenedFiles>({ pending: [], handoff: false });

/** Access the store (drop-in accessor). */
export const useOpenedFilesStore = (): OpenedFiles => openedFilesState;

/** Queue staged PDFs, ignoring entries already present (by path). */
export const addOpenedFiles = (files: StagedPdf[]): void => {
  for (const file of files) {
    if (!openedFilesState.pending.some((p) => p.path === file.path))
      openedFilesState.pending.push(file);
  }
};

/** Consume only the assigned paths; newer OS deliveries may already be queued. */
export const consumeOpenedFiles = (paths: string[]): void => {
  const consumed = new Set(paths);
  openedFilesState.pending = openedFilesState.pending.filter((file) => !consumed.has(file.path));
};

/** Drop every staged entry (after assignment, handoff or cancel). */
export const clearOpenedFiles = (): void => {
  openedFilesState.pending = [];
  openedFilesState.handoff = false;
};
