/**
 * Tests für den fabricStore (Pinia-Store).
 *
 * Deckt die CRUD-Actions sowie die Loading-Flags (isLoading, isSaving, isDeleting) ab.
 * Die Tauri-API (`fabricApi`) wird gemockt, um die Store-Logik isoliert testen zu können.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';
import { useFabricStore } from 'src/stores/fabricStore';
import type { Fabric } from 'src/types/extendedFabric';
import { debug, error } from '@tauri-apps/plugin-log';

// Mock der fabricApi
vi.mock('src/api/fabric', () => ({
  fabricApi: {
    getAll: vi.fn(),
    getHidden: vi.fn(async () => []),
    save: vi.fn(),
    deleteFabric: vi.fn(),
    restoreFabric: vi.fn(async () => 1),
    purgeHiddenUnused: vi.fn(async () => 0),
  },
}));

import { fabricApi } from 'src/api/fabric';

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
}));

describe('fabricStore', () => {
  beforeEach(() => {
    // Frische Pinia-Instanz für jeden Test
    setActivePinia(createPinia());
    // Mocks zurücksetzen
    vi.clearAllMocks();
  });

  const sampleFabric: Fabric = {
    id: '1',
    name: 'Test Fabric',
    length: 5.0,
    width: 1.5,
    costs: null,
    totalCosts: null,
    hidden: false,
    producer: 'TestProducer',
    kindOfFabricId: '1',
    dateOfPurchase: null,
    fotoPath: null,
    newFotoPath: null,
    folderId: null,
    projects: [],
  };

  describe('loadFabrics', () => {
    it('lädt Fabrics und setzt isLoading korrekt', async () => {
      const mockData: Fabric[] = [{ ...sampleFabric }];
      vi.mocked(fabricApi.getAll).mockResolvedValue(mockData);

      const store = useFabricStore();
      expect(store.isLoading).toBe(false);

      const loadPromise = store.loadFabrics();
      // isLoading sollte während des Ladens true sein
      expect(store.isLoading).toBe(true);

      await loadPromise;

      expect(store.fabrics).toEqual(mockData);
      expect(store.isLoading).toBe(false);
      expect(store.hasError).toBeNull();
    });

    it('setzt hasError bei Fehlschlag und setzt isLoading zurück', async () => {
      vi.mocked(fabricApi.getAll).mockRejectedValue('API-Fehler');

      const store = useFabricStore();
      await store.loadFabrics();

      expect(store.hasError).toBe('API-Fehler');
      expect(store.isLoading).toBe(false);
    });

    it('lädt nur einmal und überspringt weitere Aufrufe ohne force', async () => {
      vi.mocked(fabricApi.getAll).mockResolvedValue([]);
      const store = useFabricStore();

      await store.loadFabrics();
      await store.loadFabrics();

      expect(fabricApi.getAll).toHaveBeenCalledTimes(1);
    });

    it('lädt mit force erneut', async () => {
      vi.mocked(fabricApi.getAll).mockResolvedValue([]);
      const store = useFabricStore();

      await store.loadFabrics();
      await store.loadFabrics(true);

      expect(fabricApi.getAll).toHaveBeenCalledTimes(2);
    });
  });

  describe('saveFabric', () => {
    it('protokolliert keine Stoffnamen oder Hersteller beim Speichern', async () => {
      vi.mocked(fabricApi.save).mockResolvedValue(sampleFabric);

      await useFabricStore().saveFabric(sampleFabric);

      const logs = JSON.stringify([vi.mocked(debug).mock.calls, vi.mocked(error).mock.calls]);
      expect(debug).toHaveBeenCalled();
      expect(logs).not.toContain(sampleFabric.name);
      expect(logs).not.toContain(sampleFabric.producer);
    });

    it('fügt eine neue Fabric hinzu (create) und setzt isSaving', async () => {
      const newFabric: Fabric = { ...sampleFabric, id: '1' };
      vi.mocked(fabricApi.save).mockResolvedValue(newFabric);

      const store = useFabricStore();
      expect(store.isSaving).toBe(false);

      const savePromise = store.saveFabric({ ...sampleFabric, id: '' });
      // isSaving sollte während des Speicherns true sein
      expect(store.isSaving).toBe(true);

      await savePromise;

      expect(store.fabrics).toHaveLength(1);
      expect(store.fabrics[0]).toEqual(newFabric);
      expect(store.isSaving).toBe(false);
    });

    it('aktualisiert eine vorhandene Fabric (update)', async () => {
      const updated: Fabric = { ...sampleFabric, name: 'Updated Fabric' };
      vi.mocked(fabricApi.save).mockResolvedValue(updated);

      const store = useFabricStore();
      store.fabrics = [{ ...sampleFabric }];

      await store.saveFabric({ ...sampleFabric, name: 'Updated Fabric' });

      expect(store.fabrics).toHaveLength(1);
      expect(store.fabrics[0]!.name).toBe('Updated Fabric');
    });

    it('setzt hasError bei Fehlschlag und setzt isSaving zurück', async () => {
      vi.mocked(fabricApi.save).mockRejectedValue('Save-Fehler');

      const store = useFabricStore();
      await store.saveFabric({ ...sampleFabric, id: '' });

      expect(store.hasError).toBe('Save-Fehler');
      expect(store.isSaving).toBe(false);
    });
  });

  describe('deleteFabric', () => {
    it('entfernt eine Fabric aus dem Store und setzt isDeleting', async () => {
      vi.mocked(fabricApi.deleteFabric).mockResolvedValue({ id: '1', hidden: false });

      const store = useFabricStore();
      store.fabrics = [{ ...sampleFabric }, { ...sampleFabric, id: '2', name: 'Fabric 2' }];
      expect(store.isDeleting).toBe(false);

      const deletePromise = store.deleteFabric(sampleFabric);
      // isDeleting sollte während des Löschens true sein
      expect(store.isDeleting).toBe(true);

      await deletePromise;

      expect(store.fabrics).toHaveLength(1);
      expect(store.fabrics.find((f) => f.id === '1')).toBeUndefined();
      expect(store.isDeleting).toBe(false);
    });

    it('tut nichts, wenn die ID nicht im Store existiert', async () => {
      vi.mocked(fabricApi.deleteFabric).mockResolvedValue({ id: '99', hidden: false });

      const store = useFabricStore();
      store.fabrics = [{ ...sampleFabric }];

      await store.deleteFabric({ ...sampleFabric, id: '99' });

      expect(store.fabrics).toHaveLength(1);
      expect(store.isDeleting).toBe(false);
    });

    it('setzt isDeleting bei Fehlschlag zurück', async () => {
      vi.mocked(fabricApi.deleteFabric).mockRejectedValue('Delete-Fehler');

      const store = useFabricStore();
      store.fabrics = [{ ...sampleFabric }];

      await store.deleteFabric(sampleFabric);

      // Bei Fehlschlag sollte das Fabric nicht entfernt werden
      expect(store.fabrics).toHaveLength(1);
      expect(store.isDeleting).toBe(false);
    });
  });
});
