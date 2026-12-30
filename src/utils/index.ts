import { PHOTO_QUALITY_PRESETS, useSettingsStore } from 'src/stores/settingsStore';
import { bumpPdfThumbnailVersion } from 'src/stores/pdfThumbnails';
import type { Pattern } from 'src/types/extendedPattern';

/**
 * Convert file object to base64 data url string.
 * @deprecated Kept for backwards compatibility; the app now streams files to
 *   disk via {@link saveFileToDisk} to avoid base64 memory overhead on mobile.
 */
export const toBase64 = (file: File): Promise<string> =>
  new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.readAsDataURL(file);
    reader.onload = () => {
      resolve(reader.result as string);
    };
    reader.onerror = reject;
  });

/** Log an error to the native log (best effort, no throw). */
const logError = async (message: string): Promise<void> => {
  try {
    const { error } = await import('@tauri-apps/plugin-log');
    await error(message);
  } catch {
    /* ignore */
  }
};

/**
 * Stream a file directly to the app data directory using the Tauri FS plugin.
 *
 * The original bytes are written **unchanged** (no downscale/re-encode), so the
 * full-quality file is kept for download/sharing; the backend later generates a
 * smaller preview for fast display. Streaming avoids loading the file into the
 * JS heap, preventing OOM crashes on large phone photos/PDFs.
 *
 * @param file - The File to save
 * @param subdir - Subdirectory under the app data dir (e.g. 'fabric', 'project', 'pattern')
 * @param fallbackExt - Extension to use if the filename has none
 * @returns Promise resolving to the absolute path of the saved file
 */
export const saveFileToDisk = async (
  file: File,
  subdir: string,
  fallbackExt = 'bin',
): Promise<string> => {
  const { appDataDir, join } = await import('@tauri-apps/api/path');
  const { mkdir, writeFile } = await import('@tauri-apps/plugin-fs');

  const dir = await join(await appDataDir(), subdir);
  await mkdir(dir, { recursive: true });

  const ext = (file.name.split('.').pop() || fallbackExt).toLowerCase();
  const filePath = await join(dir, `${crypto.randomUUID()}.${ext}`);
  await writeFile(filePath, file.stream());
  return filePath;
};

/**
 * Save a PDF file directly to the app data directory.
 * @deprecated Use {@link saveFileToDisk} directly.
 */
export const savePdfToDisk = (file: File): Promise<string> =>
  saveFileToDisk(file, 'pattern', 'pdf');

/**
 * Downscale a stored photo in place and write its preview in **one pass** according to
 * the user's photo-quality setting. The heavy lifting runs in Rust (`process_photo`),
 * so the image is decoded only once and saving stays fast.
 * @returns The path (unchanged when the setting is `original` or the file cannot be processed).
 */
const processStoredPhoto = async (path: string): Promise<string> => {
  const { photoQuality } = useSettingsStore();
  if (photoQuality === 'original') return path;
  const { maxDimension, quality } = PHOTO_QUALITY_PRESETS[photoQuality];
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('process_photo', { path, maxDimension, quality });
  } catch (e) {
    console.warn('processStoredPhoto: keeping the original size', e);
    await logError(`processStoredPhoto failed: ${String(e)}`);
  }
  return path;
};

/**
 * Save a photo to the app data dir, optionally downscaled (see {@link saveFileToDisk}
 * and the `photoQuality` setting).
 * @param subdir - Subdirectory under the app data dir (e.g. 'fabric', 'project')
 */
export const savePhotoToDisk = async (file: File, subdir: string): Promise<string> =>
  processStoredPhoto(await saveFileToDisk(file, subdir, 'jpg'));

/**
 * Renders the first page of a PDF to a small PNG sidecar used as a thumbnail.
 *
 * Android's system WebView cannot render PDFs in `<object>`/`<embed>`, so a
 * raster thumbnail is generated once at upload time. The thumbnail path is
 * derived deterministically from the PDF path (`<uuid>.pdf` -> `<uuid>.thumb.png`).
 *
 * @returns The thumbnail path, or `null` when rendering is not possible.
 */
export const generatePdfThumbnail = async (pdfPath: string): Promise<string | null> => {
  try {
    const pdfjs = await import('pdfjs-dist');
    const workerUrl = (await import('pdfjs-dist/build/pdf.worker.min.mjs?url')).default;
    pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

    const { convertFileSrc } = await import('@tauri-apps/api/core');
    const doc = await pdfjs.getDocument({ url: convertFileSrc(pdfPath) }).promise;
    const page = await doc.getPage(1);

    const baseViewport = page.getViewport({ scale: 1 });
    const scale = 200 / baseViewport.width;
    const viewport = page.getViewport({ scale });

    const canvas = document.createElement('canvas');
    canvas.width = Math.ceil(viewport.width);
    canvas.height = Math.ceil(viewport.height);
    const context = canvas.getContext('2d');
    if (!context) return null;

    await page.render({ canvas, canvasContext: context, viewport }).promise;

    const blob: Blob | null = await new Promise((resolve) =>
      canvas.toBlob((b) => resolve(b), 'image/png'),
    );
    if (!blob) return null;

    const thumbPath = pdfPath.replace(/\.pdf$/i, '.thumb.png');
    const { writeFile } = await import('@tauri-apps/plugin-fs');
    await writeFile(thumbPath, new Uint8Array(await blob.arrayBuffer()));
    return thumbPath;
  } catch (e) {
    // The webview console is NOT captured in the exported log on mobile (the log
    // plugin's `Webview` target is desktop-only), so report through the log plugin —
    // otherwise a failed thumbnail is invisible in a bug report (#23).
    console.warn('generatePdfThumbnail: could not render thumbnail', e);
    await logError(`generatePdfThumbnail failed for ${pdfPath}: ${String(e)}`);
    return null;
  }
};

/**
 * Derives the deterministic thumbnail path for a PDF file.
 * @returns The thumbnail path, or `null` if the path is not a `.pdf`.
 */
export const pdfThumbnailPath = (pdfPath: string | null): string | null =>
  pdfPath && /\.pdf$/i.test(pdfPath) ? pdfPath.replace(/\.pdf$/i, '.thumb.png') : null;

/** PDF paths whose thumbnail was already attempted this app session (loop guard). */
const attemptedPdfThumbnails = new Set<string>();

/**
 * Heal a missing PDF thumbnail in the background: render the sidecar PNG when it is
 * absent, at most once per path per app session — a PDF that cannot be rendered must
 * not be retried on every render pass. Errors never throw.
 * @returns `true` when this call found or created a thumbnail; `false` on a repeat
 *   call in the same session (the path is already registered) or when it failed.
 */
export const ensurePdfThumbnail = async (pdfPath: string): Promise<boolean> => {
  // Register before any await so a repeated call in the same session stays cheap.
  if (attemptedPdfThumbnails.has(pdfPath)) return false;
  attemptedPdfThumbnails.add(pdfPath);

  const thumbPath = pdfThumbnailPath(pdfPath);
  if (!thumbPath) return false;

  try {
    const { exists } = await import('@tauri-apps/plugin-fs');
    if (await exists(thumbPath)) return true;
  } catch (e) {
    console.warn('ensurePdfThumbnail: could not check for the thumbnail', e);
    return false;
  }

  if (!(await generatePdfThumbnail(pdfPath))) return false;
  // Re-request the freshly written PNG in renderers whose q-img already failed.
  bumpPdfThumbnailVersion();
  return true;
};

/**
 * A staged PDF plus the original file name it was derived from (a best-effort hint
 * for the UI's display name). The stored file itself stays `<uuid>.pdf`.
 */
export interface StagedPdf {
  path: string;
  name?: string | null;
}

/**
 * Download a PDF from a public URL via the backend (`import_pattern_pdf`) and store it
 * under `$APPDATA/pattern`. The backend validates the URL, enforces a size limit and
 * verifies the content type; its thumbnail is rendered afterwards by
 * {@link generatePdfThumbnail}, exactly like a picked file.
 * @returns The staged path plus a best-effort display-name hint (the response's
 *   `Content-Disposition` file name, else the last URL segment).
 * @throws A stable backend error code (`invalid_url`, `download_failed`, `not_pdf`,
 *   `too_large`, `save_failed`) — the caller maps it to a friendly message.
 */
export const importPdfFromUrl = async (url: string): Promise<StagedPdf> => {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<StagedPdf>('import_pattern_pdf', { url });
};

/**
 * Copy a `content://` URI handed over by Android (browser, file manager, share) into
 * the app cache and return the local path plus the provider's display name.
 *
 * Rust cannot read `content://` URIs, and the native plugin call must not be made from
 * the backend's run-loop task (its response only arrives in the command context), so
 * the copy happens here.
 */
const copyContentUriToCache = async (uri: string): Promise<StagedPdf> => {
  const { invoke } = await import('@tauri-apps/api/core');
  return await invoke<StagedPdf>('plugin:native-camera|copy_content_uri_to_cache', {
    uri,
  });
};

/** Validate and stage a local PDF into `$APPDATA/pattern`; returns the stored path. */
const stagePatternPdf = async (path: string): Promise<StagedPdf> => {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<StagedPdf>('stage_pattern_pdf', { path });
};

/**
 * Drain the PDFs the OS handed over and return ready-to-use staged entries
 * (path + original name hint).
 *
 * A `file://` handoff arrives already staged by the backend; an Android `content://`
 * URI is first copied into the app cache (native step, which yields the provider's
 * display name) and then staged. A URI that cannot be read (e.g. the sender granted
 * no read access) is skipped.
 */
export const takeOpenedPatternPdfs = async (): Promise<StagedPdf[]> => {
  const { invoke } = await import('@tauri-apps/api/core');
  const entries = await invoke<StagedPdf[]>('take_opened_files');
  const staged: StagedPdf[] = [];
  for (const entry of entries) {
    if (!entry.path.startsWith('content://')) {
      staged.push(entry);
      continue;
    }
    try {
      const copied = await copyContentUriToCache(entry.path);
      const stored = await stagePatternPdf(copied.path);
      staged.push({
        path: stored.path,
        // Prefer the provider's name over the temp cache file name.
        name: copied.name ?? stored.name ?? null,
      });
    } catch (e) {
      console.warn('takeOpenedPatternPdfs: could not read a handed-over file', e);
    }
  }
  return staged;
};

/**
 * Attach already-staged PDFs (e.g. from an OS handoff) to an existing pattern.
 * Renders each first-page thumbnail like a picked file, so the pattern gets a
 * preview, then persists the link through the backend. The handed-over original
 * names are stored as display names.
 * @returns The updated pattern.
 * @throws Backend error as string on failure.
 */
export const attachPdfsToPattern = async (
  patternId: string,
  files: StagedPdf[],
): Promise<Pattern> => {
  await Promise.all(files.map((file) => generatePdfThumbnail(file.path)));
  const displayNames: Record<string, string> = {};
  for (const file of files) if (file.name) displayNames[file.path] = file.name;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<Pattern>('attach_pdfs_to_pattern', {
    patternId,
    paths: files.map((file) => file.path),
    displayNames,
  });
};

/**
 * Take a photo with the device's **native camera app** (Android ACTION_IMAGE_CAPTURE,
 * iOS UIImagePickerController) through the local `native-camera` Tauri plugin.
 * @returns The absolute path of the captured JPEG (app cache dir), or `null` on
 *   cancellation / when no native camera is available (e.g. desktop).
 */
export const takeNativePhoto = async (): Promise<string | null> => {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const res = await invoke<{ path: string }>('plugin:native-camera|take_picture');
    return res?.path ?? null;
  } catch (e) {
    console.warn('takeNativePhoto: native camera unavailable', e);
    await logError(`takeNativePhoto failed: ${String(e)}`);
    return null;
  }
};

/**
 * Move a captured/picked temp photo into the app data dir and return the new path.
 * The copy runs in **Rust** (`store_captured_photo`) so it is not subject to the
 * frontend FS-plugin scopes, which reject the app-cache path on iOS.
 */
export const storeCapturedPhoto = async (
  sourcePath: string,
  subdir: string,
): Promise<string | null> => {
  try {
    const ext = (sourcePath.split('.').pop() || 'jpg').toLowerCase();
    const filename = `${crypto.randomUUID()}.${ext}`;
    const { invoke } = await import('@tauri-apps/api/core');
    const stored = await invoke<string>('store_captured_photo', {
      sourcePath,
      subdir,
      filename,
    });
    return processStoredPhoto(stored);
  } catch (e) {
    console.error('storeCapturedPhoto: could not store the captured photo', e);
    await logError(`storeCapturedPhoto failed: ${String(e)}`);
    return null;
  }
};

/**
 * Take a photo with the native camera and store it permanently.
 * @param onTemp - Called with the temporary capture path **before** the heavy
 *   downscale/preview runs, so the UI can show the photo immediately.
 * @returns The final path in `$APPDATA/<subdir>`, or `null` if unavailable/cancelled.
 */
export const takePhotoToDisk = async (
  subdir: string,
  onTemp?: (tempPath: string) => void,
): Promise<string | null> => {
  const temp = await takeNativePhoto();
  if (!temp) return null;
  onTemp?.(temp);
  return storeCapturedPhoto(temp, subdir);
};

/**
 * Pick an image from the device **photo library** via the native picker and store
 * it permanently in `$APPDATA/<subdir>`.
 * @param onTemp - Called with the temporary picked path **before** the heavy
 *   downscale/preview runs, so the UI can show the photo immediately.
 * @returns The final path, or `null` if unavailable/cancelled (caller falls back
 *   to the web file input).
 */
export const pickImageToDisk = async (
  subdir: string,
  onTemp?: (tempPath: string) => void,
): Promise<string | null> => {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const res = await invoke<{ path: string }>('plugin:native-camera|pick_image');
    const temp = res?.path ?? null;
    if (!temp) return null;
    onTemp?.(temp);
    return storeCapturedPhoto(temp, subdir);
  } catch (e) {
    console.warn('pickImageToDisk: native picker unavailable', e);
    await logError(`pickImageToDisk failed: ${String(e)}`);
    return null;
  }
};

/**
 * Share a file via the system share sheet (mobile) or open it with the default
 * app as a fallback.
 */
export const shareFile = async (path: string): Promise<void> => {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('plugin:native-camera|share_file', { path });
  } catch (e) {
    console.warn('shareFile: native share unavailable, falling back to opener', e);
    const { openPath } = await import('@tauri-apps/plugin-opener');
    await openPath(path);
  }
};

/** Result of a backup export: the written archive and whether to share it. */
export interface BackupExportResult {
  /** Absolute path of the written archive. */
  path: string;
  /** `true` on mobile (hand to the system share sheet), `false` on desktop (saved). */
  share: boolean;
}

/**
 * Create a full backup archive (database, media, settings) via the backend.
 *
 * Flushes the settings store to `settings.json` first so the archive contains the
 * current preferences (best effort — a failure must not block the export), then
 * invokes the `export_backup` command.
 * @param dateLabel Archive name label, `yyyy-MM-dd` (UTC).
 * @returns The written archive, or `null` when the user cancelled the desktop save dialog.
 */
export const exportBackup = async (
  dateLabel = new Date().toISOString().slice(0, 10),
): Promise<BackupExportResult | null> => {
  try {
    const { load } = await import('@tauri-apps/plugin-store');
    const store = await load('settings.json', { defaults: {}, autoSave: true });
    await store.set('app', { ...useSettingsStore() });
    await store.save();
  } catch (e) {
    console.warn('exportBackup: could not flush the settings', e);
  }
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<BackupExportResult | null>('export_backup', { dateLabel });
};

/** Metadata preview of a staged backup archive, shown before restoring. */
export interface RestorePreview {
  /** Backup creation time (Unix seconds). */
  createdAt: number;
  appVersion: string;
  formatVersion: number;
  fileCount: number;
  counts: {
    patterns: number;
    fabrics: number;
    projects: number;
    files: number;
    knowledge?: number;
  };
}

/**
 * Stream a picked backup archive into the cache inbox and return its job id.
 *
 * The file is copied unchanged (no base64) into `<appCacheDir>/restore-inbox/<uuid>.tar.xz`
 * so the backend can read it; the same `uuid` is the `jobId` for {@link commitRestore}.
 * @returns The job id (uuid) identifying the staged archive.
 */
export const stageBackupFile = async (file: File): Promise<string> => {
  const { appCacheDir, join } = await import('@tauri-apps/api/path');
  const { mkdir, writeFile } = await import('@tauri-apps/plugin-fs');

  const dir = await join(await appCacheDir(), 'restore-inbox');
  await mkdir(dir, { recursive: true });

  const jobId = crypto.randomUUID();
  const path = await join(dir, `${jobId}.tar.xz`);
  await writeFile(path, file.stream());
  return jobId;
};

/** Absolute path of a staged inbox archive (used to clean it up on failure). */
const inboxPath = async (jobId: string): Promise<string> => {
  const { appCacheDir, join } = await import('@tauri-apps/api/path');
  return join(await appCacheDir(), 'restore-inbox', `${jobId}.tar.xz`);
};

/**
 * Remove a staged inbox archive (best effort) — used when a prepare is abandoned.
 * @param jobId Job id returned by {@link stageBackupFile}.
 */
export const discardStagedBackup = async (jobId: string): Promise<void> => {
  try {
    const { remove } = await import('@tauri-apps/plugin-fs');
    await remove(await inboxPath(jobId));
  } catch {
    /* ignore cleanup errors */
  }
};

/**
 * Validate a staged archive without touching the live data and return its preview.
 *
 * On failure the staged inbox file is deleted (best effort) so a retry starts clean.
 * @param jobId Job id returned by {@link stageBackupFile}.
 */
export const commitRestore = async (jobId: string): Promise<RestorePreview> => {
  const { invoke } = await import('@tauri-apps/api/core');
  try {
    return await invoke<RestorePreview>('import_backup', { jobId });
  } catch (e) {
    await discardStagedBackup(jobId);
    throw e;
  }
};

/** A backup chosen and prepared natively on desktop. */
export interface PickedRestore {
  /** Job id of the prepared restore. */
  jobId: string;
  /** Validated metadata preview shown before restoring. */
  preview: RestorePreview;
}

/**
 * Desktop only: open the native file picker, stage and validate the chosen backup,
 * and return its job id + preview. Returns `null` when the user cancels the picker.
 */
export const pickRestoreBackup = async (): Promise<PickedRestore | null> => {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<PickedRestore | null>('pick_restore_backup');
};

/**
 * Export the app's log files (bundled as a `.tar.xz` by the backend) and open the system
 * share sheet, so a bug report can be sent from the device.
 * @returns The archive path, or `null` when the export is unavailable (desktop/web).
 */
export const shareDebugLogs = async (): Promise<string | null> => {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    // `userAgent` gives the backend the technical device/OS detail without a new plugin.
    const path = await invoke<string>('export_debug_logs', { userAgent: navigator.userAgent });
    if (!path) return null;
    await shareFile(path);
    return path;
  } catch (e) {
    console.warn('shareDebugLogs: could not export the logs', e);
    await logError(`shareDebugLogs failed: ${String(e)}`);
    return null;
  }
};

// ── Unit / currency formatting ──────────────────────────────────────────────
/** Length dimension units supported by the settings page. */
export type LengthUnit = 'm' | 'cm' | 'in';

/** Factor to convert one unit into meters (canonical base unit). */
const METERS_PER_UNIT: Record<LengthUnit, number> = { m: 1, cm: 0.01, in: 0.0254 };
/** Decimals used when formatting a length in the given unit. */
const UNIT_DECIMALS: Record<LengthUnit, number> = { m: 1, cm: 0, in: 1 };

/** Convert a canonical meter value into the given display unit. */
export const fromMeters = (meters: number, unit: LengthUnit): number =>
  meters / METERS_PER_UNIT[unit];
/** Convert a value in the given unit back into canonical meters. */
export const toMeters = (value: number, unit: LengthUnit): number => value * METERS_PER_UNIT[unit];

/** Convert a canonical price per meter into a price per the given unit (e.g. €/m → €/cm). */
export const priceFromMeters = (pricePerMeter: number, unit: LengthUnit): number =>
  pricePerMeter * METERS_PER_UNIT[unit];
/** Convert a price per the given unit back into a canonical price per meter. */
export const priceToMeters = (pricePerUnit: number, unit: LengthUnit): number =>
  pricePerUnit / METERS_PER_UNIT[unit];

/** Format a canonical meter value for display, e.g. `1.5 m` / `150 cm` / `59.1 in`. */
export const formatLength = (meters: number | null | undefined, unit: LengthUnit): string => {
  if (meters == null) return '—';
  return `${fromMeters(meters, unit).toFixed(UNIT_DECIMALS[unit])} ${unit}`;
};

/** Format a canonical meter value as a plain number string (unit shown separately). */
export const formatUnitValue = (meters: number | null | undefined, unit: LengthUnit): string => {
  if (meters == null) return '';
  return fromMeters(meters, unit).toFixed(UNIT_DECIMALS[unit]);
};

/** Format a monetary value using the given currency and locale. */
export const formatCurrency = (
  value: number | null | undefined,
  currency: string,
  locale = 'de',
): string => {
  if (value == null) return '—';
  try {
    return new Intl.NumberFormat(locale, { style: 'currency', currency }).format(value);
  } catch {
    return `${value.toFixed(2)} ${currency}`;
  }
};
