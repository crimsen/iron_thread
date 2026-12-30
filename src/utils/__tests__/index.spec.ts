/**
 * Tests für die Utils (src/utils/index.ts).
 *
 * Prüft die base64-Konvertierung sowie das Schreiben von PDFs auf die Platte.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { DEFAULT_SETTINGS, applySettings } from 'src/stores/settingsStore';

vi.mock('@tauri-apps/api/path', () => ({
  appDataDir: vi.fn().mockResolvedValue('/data/app'),
  join: vi.fn(async (...parts: string[]) => parts.join('/')),
}));

vi.mock('@tauri-apps/plugin-fs', () => ({
  mkdir: vi.fn().mockResolvedValue(undefined),
  writeFile: vi.fn().mockResolvedValue(undefined),
  exists: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn().mockResolvedValue(true),
  convertFileSrc: vi.fn((p: string) => `asset://${p}`),
}));

// pdfjs + canvas would need a real worker/renderer; stub just enough so the real
// `generatePdfThumbnail` writes its sidecar via the mocked FS plugin.
vi.mock('pdfjs-dist', () => ({
  GlobalWorkerOptions: {},
  getDocument: () => ({
    promise: Promise.resolve({
      getPage: () =>
        Promise.resolve({
          getViewport: ({ scale = 1 }: { scale?: number }) => ({
            width: 200 * scale,
            height: 300 * scale,
          }),
          render: () => ({ promise: Promise.resolve() }),
        }),
    }),
  }),
}));

vi.mock('pdfjs-dist/build/pdf.worker.min.mjs?url', () => ({ default: 'worker.mjs' }));

import {
  toBase64,
  saveFileToDisk,
  savePhotoToDisk,
  savePdfToDisk,
  pdfThumbnailPath,
  ensurePdfThumbnail,
  importPdfFromUrl,
  takeOpenedPatternPdfs,
  shareDebugLogs,
  fromMeters,
  toMeters,
  priceFromMeters,
  priceToMeters,
  formatLength,
  formatUnitValue,
  formatCurrency,
} from 'src/utils';

describe('toBase64', () => {
  it('liefert einen data-URL-String für eine Datei', async () => {
    const file = new File(['hello'], 'test.txt', { type: 'text/plain' });
    const result = await toBase64(file);
    expect(result.startsWith('data:')).toBe(true);
  });
});

describe('saveFileToDisk', () => {
  beforeEach(() => vi.clearAllMocks());

  it('streamt das Original in den Ziel-Unterordner (ohne Base64)', async () => {
    const { mkdir, writeFile } = await import('@tauri-apps/plugin-fs');
    const file = new File(['image-bytes'], 'photo.jpg', { type: 'image/jpeg' });

    const path = await saveFileToDisk(file, 'fabric', 'jpg');

    expect(mkdir).toHaveBeenCalledWith('/data/app/fabric', { recursive: true });
    expect(writeFile).toHaveBeenCalledTimes(1);
    expect(path.startsWith('/data/app/fabric/')).toBe(true);
    expect(path.endsWith('.jpg')).toBe(true);
  });

  it('streamt Wissensbilder unverändert unabhängig von der Fotoqualität', async () => {
    const { writeFile } = await import('@tauri-apps/plugin-fs');
    const { invoke } = await import('@tauri-apps/api/core');
    const file = new File(['image-original'], 'original.PNG', { type: 'image/png' });
    const stream = file.stream();
    vi.spyOn(file, 'stream').mockReturnValueOnce(stream);
    applySettings({ photoQuality: 'low' });
    try {
      const path = await saveFileToDisk(file, 'knowledge', 'png');
      expect(path).toMatch(/^\/data\/app\/knowledge\/.+\.png$/);
      expect(writeFile).toHaveBeenCalledExactlyOnceWith(path, stream);
      expect(invoke).not.toHaveBeenCalled();
    } finally {
      applySettings({ ...DEFAULT_SETTINGS });
    }
  });
});

describe('savePhotoToDisk', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    applySettings({ ...DEFAULT_SETTINGS });
  });

  it('speichert unverändert, wenn die Qualität "original" ist', async () => {
    const { invoke } = await import('@tauri-apps/api/core');
    const file = new File(['image-bytes'], 'photo.jpg', { type: 'image/jpeg' });

    const path = await savePhotoToDisk(file, 'fabric');

    expect(path.startsWith('/data/app/fabric/')).toBe(true);
    expect(invoke).not.toHaveBeenCalled();
  });

  it('verkleinert mit den Preset-Werten der gewählten Qualität', async () => {
    applySettings({ photoQuality: 'medium' });
    const { invoke } = await import('@tauri-apps/api/core');
    const file = new File(['image-bytes'], 'photo.jpg', { type: 'image/jpeg' });

    const path = await savePhotoToDisk(file, 'fabric');

    expect(invoke).toHaveBeenCalledWith('process_photo', {
      path,
      maxDimension: 1600,
      quality: 80,
    });
  });
});

describe('savePdfToDisk', () => {
  beforeEach(() => vi.clearAllMocks());

  it('legt das pattern-Verzeichnis an und schreibt die Datei', async () => {
    const { mkdir, writeFile } = await import('@tauri-apps/plugin-fs');
    const file = new File(['pdf-bytes'], 'doc.pdf', { type: 'application/pdf' });

    const path = await savePdfToDisk(file);

    expect(mkdir).toHaveBeenCalledWith('/data/app/pattern', { recursive: true });
    expect(writeFile).toHaveBeenCalledTimes(1);
    expect(path.startsWith('/data/app/pattern/')).toBe(true);
    expect(path.endsWith('.pdf')).toBe(true);
  });
});

describe('pdfThumbnailPath', () => {
  it('leitet den Sidecar-Pfad aus dem PDF-Pfad ab', () => {
    expect(pdfThumbnailPath('/data/pattern/a.pdf')).toBe('/data/pattern/a.thumb.png');
  });

  it('gibt null für Nicht-PDFs oder leere Werte zurück', () => {
    expect(pdfThumbnailPath('/data/pattern/a.txt')).toBeNull();
    expect(pdfThumbnailPath(null)).toBeNull();
  });
});

describe('ensurePdfThumbnail', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    // happy-dom has no 2D context; the renderer only needs a non-null context object.
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(
      {} as unknown as CanvasRenderingContext2D,
    );
  });

  it('rendert das Thumbnail, wenn der Sidecar fehlt', async () => {
    const { exists, writeFile } = await import('@tauri-apps/plugin-fs');
    vi.mocked(exists).mockResolvedValue(false);

    const result = await ensurePdfThumbnail('/data/pattern/heal-missing.pdf');

    expect(exists).toHaveBeenCalledWith('/data/pattern/heal-missing.thumb.png');
    expect(writeFile).toHaveBeenCalledWith(
      '/data/pattern/heal-missing.thumb.png',
      expect.any(Uint8Array),
    );
    expect(result).toBe(true);
  });

  it('überspringt das Rendern, wenn das Thumbnail schon existiert', async () => {
    const { exists, writeFile } = await import('@tauri-apps/plugin-fs');
    vi.mocked(exists).mockResolvedValue(true);

    const result = await ensurePdfThumbnail('/data/pattern/heal-exists.pdf');

    expect(exists).toHaveBeenCalledTimes(1);
    expect(writeFile).not.toHaveBeenCalled();
    expect(result).toBe(true);
  });

  it('versucht es pro Pfad nur einmal pro Session (Loop-Guard)', async () => {
    const { exists, writeFile } = await import('@tauri-apps/plugin-fs');
    vi.mocked(exists).mockResolvedValue(false);

    const first = await ensurePdfThumbnail('/data/pattern/heal-guard.pdf');
    const second = await ensurePdfThumbnail('/data/pattern/heal-guard.pdf');

    expect(exists).toHaveBeenCalledTimes(1);
    expect(writeFile).toHaveBeenCalledTimes(1);
    expect(first).toBe(true);
    expect(second).toBe(false);
  });
});

describe('importPdfFromUrl', () => {
  beforeEach(() => vi.clearAllMocks());

  it('gibt Pfad und Namens-Hinweis des Backends zurück', async () => {
    const { invoke } = await import('@tauri-apps/api/core');
    vi.mocked(invoke).mockResolvedValueOnce({
      path: '/data/pattern/x.pdf',
      name: 'Hose.pdf',
    });

    const result = await importPdfFromUrl('https://example.com/Hose.pdf');

    expect(result).toEqual({ path: '/data/pattern/x.pdf', name: 'Hose.pdf' });
    expect(invoke).toHaveBeenCalledWith('import_pattern_pdf', {
      url: 'https://example.com/Hose.pdf',
    });
  });
});

describe('takeOpenedPatternPdfs', () => {
  beforeEach(() => vi.clearAllMocks());

  it('reicht Pfad und Originalnamen einer Übergabe weiter', async () => {
    const { invoke } = await import('@tauri-apps/api/core');
    vi.mocked(invoke).mockResolvedValueOnce([{ path: '/data/pattern/a.pdf', name: 'Hose.pdf' }]);

    const entries = await takeOpenedPatternPdfs();

    expect(entries).toEqual([{ path: '/data/pattern/a.pdf', name: 'Hose.pdf' }]);
    expect(invoke).toHaveBeenCalledWith('take_opened_files');
  });

  it('liest den Provider-Namen einer content://-Übergabe', async () => {
    const { invoke } = await import('@tauri-apps/api/core');
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === 'take_opened_files') {
        return Promise.resolve([{ path: 'content://provider/1' }]);
      }
      if (cmd === 'plugin:native-camera|copy_content_uri_to_cache') {
        return Promise.resolve({
          path: '/cache/handoff-1.pdf',
          name: 'Kleid.pdf',
        });
      }
      if (cmd === 'stage_pattern_pdf') {
        return Promise.resolve({
          path: '/data/pattern/staged.pdf',
          name: 'handoff-1.pdf',
        });
      }
      return Promise.resolve(undefined);
    });

    const entries = await takeOpenedPatternPdfs();

    // The provider's name is preferred over the temp cache file name.
    expect(entries).toEqual([{ path: '/data/pattern/staged.pdf', name: 'Kleid.pdf' }]);
  });
});

describe('shareDebugLogs', () => {
  beforeEach(() => vi.clearAllMocks());

  it('exportiert die Logs und teilt das Archiv', async () => {
    const { invoke } = await import('@tauri-apps/api/core');
    vi.mocked(invoke).mockImplementation((cmd: string) =>
      Promise.resolve(cmd === 'export_debug_logs' ? '/cache/iron-thread-logs-1.tar.xz' : undefined),
    );

    const path = await shareDebugLogs();

    expect(path).toBe('/cache/iron-thread-logs-1.tar.xz');
    expect(invoke).toHaveBeenNthCalledWith(1, 'export_debug_logs', {
      userAgent: navigator.userAgent,
    });
    expect(invoke).toHaveBeenNthCalledWith(2, 'plugin:native-camera|share_file', {
      path: '/cache/iron-thread-logs-1.tar.xz',
    });
  });
});

describe('unit conversion & formatting', () => {
  it('rechnet zwischen Meter und Einheiten um (Roundtrip)', () => {
    expect(fromMeters(1, 'cm')).toBeCloseTo(100);
    expect(toMeters(100, 'cm')).toBeCloseTo(1);
    expect(fromMeters(1, 'in')).toBeCloseTo(39.3701, 2);
    expect(toMeters(39.3701, 'in')).toBeCloseTo(1, 3);
  });

  it('formatLength hängt die Einheit an', () => {
    expect(formatLength(1.5, 'm')).toBe('1.5 m');
    expect(formatLength(1, 'cm')).toBe('100 cm');
    expect(formatLength(null, 'm')).toBe('—');
  });

  it('formatUnitValue liefert eine Zahl ohne Einheit', () => {
    expect(formatUnitValue(1.5, 'm')).toBe('1.5');
    expect(formatUnitValue(null, 'm')).toBe('');
  });

  it('formatCurrency formatiert mit Währungssymbol', () => {
    expect(formatCurrency(12.5, 'EUR', 'de')).toContain('12,50');
    expect(formatCurrency(null, 'EUR')).toBe('—');
  });

  it('rechnet Preise pro Meter in die Einheit um (Roundtrip)', () => {
    // 10 €/m entsprechen 0,10 €/cm bzw. 0,254 €/in.
    expect(priceFromMeters(10, 'm')).toBeCloseTo(10);
    expect(priceFromMeters(10, 'cm')).toBeCloseTo(0.1);
    expect(priceFromMeters(10, 'in')).toBeCloseTo(0.254, 3);
    expect(priceToMeters(0.1, 'cm')).toBeCloseTo(10);
    expect(priceToMeters(0.254, 'in')).toBeCloseTo(10, 2);
  });
});
