/**
 * Tests for the patternStore (Pinia store).
 *
 * Covers CRUD actions, with focus on the `isSaving` loading flag
 * that drives the LoadingOverlay in pattern components.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';
import { usePatternStore } from 'src/stores/patternStore';
import type { Pattern } from 'src/types/extendedPattern';
import { debug, error } from '@tauri-apps/plugin-log';

// Mock der patternApi
vi.mock('src/api/pattern', () => ({
  patternApi: {
    getAll: vi.fn(),
    save: vi.fn(),
    deletePattern: vi.fn(),
  },
}));

import { patternApi } from 'src/api/pattern';

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
}));

const samplePattern: Pattern = {
  id: '',
  name: 'Test Pattern',
  designer: 'Test Designer',
  price: 10.99,
  projects: [],
  sizes: [],
  categories: [],
  folderId: null,
  filePaths: [],
  newFilePaths: [],
  mainFilePath: null,
};

const savedPattern: Pattern = {
  id: '1',
  name: 'Test Pattern',
  designer: 'Test Designer',
  price: 10.99,
  projects: [],
  sizes: [],
  categories: [],
  folderId: null,
  filePaths: [],
  newFilePaths: [],
  mainFilePath: null,
};

describe('patternStore', () => {
  beforeEach(() => {
    // Frische Pinia-Instanz für jeden Test
    setActivePinia(createPinia());
    // Mocks zurücksetzen
    vi.clearAllMocks();
  });

  describe('loadPatterns', () => {
    it('lädt Patterns und befüllt den State', async () => {
      const mockData: Pattern[] = [
        { ...savedPattern },
        {
          id: '2',
          name: 'Pattern 2',
          designer: 'Des 2',
          price: 5.99,
          projects: [],
          sizes: [],
          categories: [],
          folderId: null,
          filePaths: [],
          newFilePaths: [],
          mainFilePath: null,
        },
      ];
      vi.mocked(patternApi.getAll).mockResolvedValue(mockData);

      const store = usePatternStore();
      await store.loadPatterns();

      expect(store.patterns).toEqual(mockData);
      expect(store.isLoading).toBe(false);
      expect(store.hasError).toBeNull();
    });

    it('setzt hasError bei Fehlschlag', async () => {
      vi.mocked(patternApi.getAll).mockRejectedValue('API-Fehler');

      const store = usePatternStore();
      await store.loadPatterns();

      expect(store.hasError).toBe('API-Fehler');
      expect(store.isLoading).toBe(false);
    });
  });

  describe('savePattern - isSaving Flag', () => {
    it('protokolliert keine Schnittmusternamen oder Designer beim Speichern', async () => {
      vi.mocked(patternApi.save).mockResolvedValue(savedPattern);

      await usePatternStore().savePattern(samplePattern);

      const logs = JSON.stringify([vi.mocked(debug).mock.calls, vi.mocked(error).mock.calls]);
      expect(debug).toHaveBeenCalled();
      expect(logs).not.toContain(samplePattern.name);
      expect(logs).not.toContain(samplePattern.designer);
    });

    it('setzt isSaving während des Speicherns und setzt es zurück', async () => {
      vi.mocked(patternApi.save).mockImplementation(
        () => new Promise<Pattern>((resolve) => setTimeout(() => resolve(savedPattern), 50)),
      );

      const store = usePatternStore();
      const savePromise = store.savePattern(samplePattern);

      // isSaving sollte sofort true sein
      expect(store.isSaving).toBe(true);

      await savePromise;

      // Nach dem Speichern ist isSaving wieder false
      expect(store.isSaving).toBe(false);
      expect(store.patterns).toHaveLength(1);
      expect(store.patterns[0]).toEqual(savedPattern);
    });

    it('setzt isSaving auch bei Fehlschlag zurück', async () => {
      vi.mocked(patternApi.save).mockRejectedValue('Save-Fehler');

      const store = usePatternStore();
      const savePromise = store.savePattern(samplePattern);

      expect(store.isSaving).toBe(true);

      await savePromise;

      expect(store.isSaving).toBe(false);
      expect(store.hasError).toBe('Save-Fehler');
    });

    it('fügt ein neues Pattern hinzu (create)', async () => {
      vi.mocked(patternApi.save).mockResolvedValue(savedPattern);

      const store = usePatternStore();
      await store.savePattern(samplePattern);

      expect(store.patterns).toHaveLength(1);
      expect(store.patterns[0]).toEqual(savedPattern);
      expect(store.isSaving).toBe(false);
    });

    it('aktualisiert ein vorhandenes Pattern (update)', async () => {
      const existing: Pattern = { ...savedPattern };
      const updated: Pattern = {
        ...savedPattern,
        name: 'Updated Pattern',
      };

      const store = usePatternStore();
      store.patterns = [{ ...existing }];

      vi.mocked(patternApi.save).mockResolvedValue(updated);
      await store.savePattern({ ...existing, name: 'Updated Pattern' });

      expect(store.patterns).toHaveLength(1);
      expect(store.patterns[0]!.name).toBe('Updated Pattern');
    });

    it('isLoading wird NICHT von savePattern berührt', async () => {
      vi.mocked(patternApi.save).mockResolvedValue(savedPattern);

      const store = usePatternStore();

      // isLoading manuell setzen (simuliert paralleles laden)
      store.isLoading = true;

      await store.savePattern(samplePattern);

      // isLoading sollte durch savePattern NICHT zurückgesetzt werden
      expect(store.isLoading).toBe(true);
      expect(store.isSaving).toBe(false);
    });
  });

  describe('deletePattern', () => {
    it('entfernt ein Pattern aus dem Store', async () => {
      const toDelete: Pattern = { ...savedPattern };

      const store = usePatternStore();
      store.patterns = [
        { ...toDelete },
        {
          id: '2',
          name: 'Pattern 2',
          designer: 'Des 2',
          price: 5.99,
          projects: [],
          sizes: [],
          categories: [],
          folderId: null,
          filePaths: [],
          newFilePaths: [],
          mainFilePath: null,
        },
      ];

      vi.mocked(patternApi.deletePattern).mockResolvedValue('1');
      await store.deletePattern(toDelete);

      expect(store.patterns).toHaveLength(1);
      expect(store.patterns.find((p) => p.id === '1')).toBeUndefined();
    });

    it('tut nichts, wenn die ID nicht im Store existiert', async () => {
      const store = usePatternStore();
      store.patterns = [{ ...savedPattern }];

      vi.mocked(patternApi.deletePattern).mockResolvedValue('99');
      await store.deletePattern({
        id: '99',
        name: 'Not Found',
        designer: null,
        price: null,
        projects: [],
        sizes: [],
        categories: [],
        folderId: null,
        filePaths: [],
        newFilePaths: [],
        mainFilePath: null,
      });

      expect(store.patterns).toHaveLength(1);
    });
  });
});
