/**
 * Tests für den kindOfFabricStore (Pinia-Store).
 *
 * Deckt die CRUD-Actions sowie die Getter-Funktionen ab.
 * Die Tauri-API (`kindOfFabricApi`) wird gemockt, um die Store-Logik
 * isoliert testen zu können.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';
import type { KindOfFabric } from 'src/types/kindOfFabric';
import { debug, error } from '@tauri-apps/plugin-log';

// Mock der kindOfFabricApi
vi.mock('src/api/kindOfFabric', () => ({
  kindOfFabricApi: {
    getAll: vi.fn(),
    save: vi.fn(),
    deleteKindOfFabric: vi.fn(),
  },
}));

import { kindOfFabricApi } from 'src/api/kindOfFabric';

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
}));

describe('kindOfFabricStore', () => {
  beforeEach(() => {
    // Frische Pinia-Instanz für jeden Test
    setActivePinia(createPinia());
    // Mocks zurücksetzen
    vi.clearAllMocks();
  });

  describe('getters', () => {
    const sampleFabrics: KindOfFabric[] = [
      { id: '1', name: 'Baumwolle', presetKey: null },
      { id: '2', name: 'Leinen', presetKey: null },
      { id: '3', name: 'Seide', presetKey: null },
    ];

    it('getKindOfFabricById findet ein Element anhand der ID', () => {
      const store = useKindOfFabricStore();
      store.kindOfFabrics = [...sampleFabrics];

      const result = store.getKindOfFabricById('2');
      expect(result).toEqual({ id: '2', name: 'Leinen', presetKey: null });
    });

    it('getKindOfFabricById gibt undefined zurück, wenn keine ID existiert', () => {
      const store = useKindOfFabricStore();
      store.kindOfFabrics = [...sampleFabrics];

      const result = store.getKindOfFabricById('99');
      expect(result).toBeUndefined();
    });

    it('filterKindOfFabricByName filtert case-insensitive', () => {
      const store = useKindOfFabricStore();
      store.kindOfFabrics = [...sampleFabrics];

      const result = store.filterKindOfFabricByName('ei');
      expect(result).toHaveLength(2);
      expect(result[0]!.name).toBe('Leinen');
      expect(result[1]!.name).toBe('Seide');
    });

    it('filterKindOfFabricByName gibt leeres Array zurück, wenn nichts matcht', () => {
      const store = useKindOfFabricStore();
      store.kindOfFabrics = [...sampleFabrics];

      const result = store.filterKindOfFabricByName('xyz');
      expect(result).toHaveLength(0);
    });
  });

  describe('loadKindOfFabrics', () => {
    it('lädt Stoffarten und befüllt den State', async () => {
      const mockData: KindOfFabric[] = [
        { id: '1', name: 'Baumwolle', presetKey: null },
        { id: '2', name: 'Leinen', presetKey: null },
      ];
      vi.mocked(kindOfFabricApi.getAll).mockResolvedValue(mockData);

      const store = useKindOfFabricStore();
      await store.loadKindOfFabrics();

      expect(store.kindOfFabrics).toEqual(mockData);
      expect(store.isLoading).toBe(false);
      expect(store.hasError).toBeNull();
    });

    it('setzt hasError bei Fehlschlag', async () => {
      vi.mocked(kindOfFabricApi.getAll).mockRejectedValue('API-Fehler');

      const store = useKindOfFabricStore();
      await store.loadKindOfFabrics();

      expect(store.hasError).toBe('API-Fehler');
      expect(store.isLoading).toBe(false);
    });
  });

  describe('saveKindOfFabric', () => {
    it('protokolliert keine Stoffartnamen beim Speichern', async () => {
      const fabricKind: KindOfFabric = { id: '', name: 'Private Stoffart', presetKey: null };
      vi.mocked(kindOfFabricApi.save).mockResolvedValue({ ...fabricKind, id: '1' });

      await useKindOfFabricStore().saveKindOfFabric(fabricKind);

      const logs = JSON.stringify([vi.mocked(debug).mock.calls, vi.mocked(error).mock.calls]);
      expect(debug).toHaveBeenCalled();
      expect(logs).not.toContain(fabricKind.name);
    });

    it('fügt eine neue Stoffart hinzu (create)', async () => {
      const saved: KindOfFabric = { id: '1', name: 'Baumwolle', presetKey: null };
      vi.mocked(kindOfFabricApi.save).mockResolvedValue(saved);

      const store = useKindOfFabricStore();
      await store.saveKindOfFabric({ id: '', name: 'Baumwolle', presetKey: null });

      expect(store.kindOfFabrics).toHaveLength(1);
      expect(store.kindOfFabrics[0]).toEqual(saved);
      expect(store.isLoading).toBe(false);
    });

    it('aktualisiert eine vorhandene Stoffart (update)', async () => {
      const existing: KindOfFabric = { id: '1', name: 'Baumwolle', presetKey: null };
      const updated: KindOfFabric = { id: '1', name: 'Bio-Baumwolle', presetKey: null };

      const store = useKindOfFabricStore();
      store.kindOfFabrics = [{ ...existing }];

      vi.mocked(kindOfFabricApi.save).mockResolvedValue(updated);
      await store.saveKindOfFabric({ id: '1', name: 'Bio-Baumwolle', presetKey: null });

      expect(store.kindOfFabrics).toHaveLength(1);
      expect(store.kindOfFabrics[0]!.name).toBe('Bio-Baumwolle');
    });

    it('setzt hasError bei Fehlschlag', async () => {
      vi.mocked(kindOfFabricApi.save).mockRejectedValue('Save-Fehler');

      const store = useKindOfFabricStore();
      await store.saveKindOfFabric({ id: '', name: 'Test', presetKey: null });

      expect(store.hasError).toBe('Save-Fehler');
      expect(store.isLoading).toBe(false);
    });
  });

  describe('deleteKindOfFabric', () => {
    it('entfernt eine Stoffart aus dem Store', async () => {
      const toDelete: KindOfFabric = { id: '2', name: 'Leinen', presetKey: null };

      const store = useKindOfFabricStore();
      store.kindOfFabrics = [
        { id: '1', name: 'Baumwolle', presetKey: null },
        { ...toDelete },
        { id: '3', name: 'Seide', presetKey: null },
      ];

      vi.mocked(kindOfFabricApi.deleteKindOfFabric).mockResolvedValue('2');
      await store.deleteKindOfFabric(toDelete);

      expect(store.kindOfFabrics).toHaveLength(2);
      expect(store.kindOfFabrics.find((k) => k.id === '2')).toBeUndefined();
    });

    it('tut nichts, wenn die ID nicht im Store existiert', async () => {
      const store = useKindOfFabricStore();
      store.kindOfFabrics = [{ id: '1', name: 'Baumwolle', presetKey: null }];

      vi.mocked(kindOfFabricApi.deleteKindOfFabric).mockResolvedValue('99');
      await store.deleteKindOfFabric({ id: '99', name: 'NichtVorhanden', presetKey: null });

      expect(store.kindOfFabrics).toHaveLength(1);
    });
  });
});
