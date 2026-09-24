/**
 * Convert file object to base64 data url string
 * @param file - The file to convert
 * @returns Promise resolving to a data URL string
 * @deprecated Use {@link savePdfToDisk} instead to avoid memory issues with large files.
 *   Reading a file as base64 doubles memory usage and causes crashes on PDFs > ~20MB.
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

/**
 * Save a PDF file directly to the app data directory using the Tauri FS plugin.
 *
 * This avoids the memory overhead of base64-encoding large files (which can crash
 * the app on PDFs > 20MB). Instead, the file is written as raw bytes directly to disk,
 * and only the file path string is passed through IPC to the Rust backend.
 *
 * @param file - The PDF File object to save
 * @returns Promise resolving to the absolute path of the saved file
 *
 * @remarks
 * Memory comparison for a 78MB PDF:
 * - Old (toBase64 + IPC): ~300-400MB peak (base64 string + JSON + Rust decode)
 * - New (savePdfToDisk): ~80MB peak (ArrayBuffer + writeFile)
 */
export const savePdfToDisk = async (file: File): Promise<string> => {
  const { appDataDir, join } = await import('@tauri-apps/api/path');
  const { mkdir, writeFile } = await import('@tauri-apps/plugin-fs');

  const appDataPath = await appDataDir();
  const patternDir = await join(appDataPath, 'pattern');

  // Ensure the pattern directory exists (recursive = create parents too)
  // Note: `appDataDir` returns a path WITHOUT trailing slash (e.g. `/data/.../app`),
  // so we MUST use `join()` to append subdirectories. String concatenation like
  // `${appDataPath}pattern` would produce `/data/.../apppattern` (missing separator).
  await mkdir(patternDir, { recursive: true });

  // Generate a unique filename using Crypto API (available in all modern browsers)
  const uuid = crypto.randomUUID();
  const filePath = await join(patternDir, `${uuid}.pdf`);

  // Read the file as raw bytes (ArrayBuffer) and write directly to disk
  const buffer = await file.arrayBuffer();
  await writeFile(filePath, new Uint8Array(buffer));

  return filePath;
};
