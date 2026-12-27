import { defineBoot } from '#q-app';
import { addOpenedFiles } from 'src/stores/openedFilesStore';
import { takeOpenedPatternPdfs } from 'src/utils';

/**
 * Collect PDFs handed over by the OS (browser "open with", file manager, share).
 *
 * The backend stages a `file://` handoff off the run-loop thread and emits a
 * payload-less `opened-files` wakeup; the drain command is the single data path. The
 * listener is registered **before** the one-time drain, so neither a cold start nor a
 * warm start can lose or duplicate an entry. A `content://` URI (Android) is copied
 * and staged by {@link takeOpenedPatternPdfs} on the frontend side.
 */
export default defineBoot(async () => {
  try {
    const { listen } = await import('@tauri-apps/api/event');
    await listen('opened-files', async () => {
      addOpenedFiles(await takeOpenedPatternPdfs());
    });
  } catch (e) {
    console.warn('openedFiles boot: could not register the listener', e);
  }

  try {
    addOpenedFiles(await takeOpenedPatternPdfs());
  } catch (e) {
    console.warn('openedFiles boot: initial drain failed', e);
  }
});
