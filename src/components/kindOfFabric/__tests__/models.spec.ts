/**
 * Tests für die KindOfFabric-Modelle (models.ts).
 *
 * Prüft das Schema, die emptyKindOfFabric-Standardwerte sowie
 * die emitSave/emitCancel/emitDelete-Helper-Funktionen.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { ref } from 'vue';
import { setActivePinia, createPinia } from 'pinia';
import {
  schema,
  emptyKindOfFabric,
  emitCancel,
  emitSave,
  emitDelete,
} from 'src/components/kindOfFabric/models';
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';
import type { KindOfFabric } from 'src/types/kindOfFabric';

// API-Mocks (für den Store)
vi.mock('src/api/kindOfFabric', () => ({
  kindOfFabricApi: {
    getAll: vi.fn(),
    save: vi.fn(),
    deleteKindOfFabric: vi.fn(),
  },
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
  convertFileSrc: vi.fn(),
}));

describe('KindOfFabric Models', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  describe('schema', () => {
    it('enthält ein einzelnes name-Feld', () => {
      expect(schema).toHaveLength(1);
      expect(schema[0]!.key).toBe('name');
      expect(schema[0]!.label).toBe('Name');
      expect(schema[0]!.type).toBe('text');
    });
  });

  describe('emptyKindOfFabric', () => {
    it('hat eine ID von -1 und einen leeren Namen', () => {
      expect(emptyKindOfFabric.id).toBe(-1);
      expect(emptyKindOfFabric.name).toBe('');
    });
  });

  describe('emitCancel', () => {
    it('setzt showDialog auf false', () => {
      const showDialog = ref(true);
      emitCancel(showDialog);
      expect(showDialog.value).toBe(false);
    });

    it('tut nichts, wenn showDialog undefined ist', () => {
      expect(() => emitCancel(undefined)).not.toThrow();
    });
  });

  describe('emitSave', () => {
    it('ruft store.saveKindOfFabric auf und schließt den Dialog', async () => {
      const { kindOfFabricApi } = await import('src/api/kindOfFabric');
      const saved: KindOfFabric = { id: 1, name: 'Baumwolle' };
      vi.mocked(kindOfFabricApi.save).mockResolvedValue(saved);

      const showDialog = ref(true);
      await emitSave({ id: -1, name: 'Baumwolle' }, showDialog);

      expect(kindOfFabricApi.save).toHaveBeenCalledOnce();
      expect(showDialog.value).toBe(false);
    });

    it('funktioniert auch ohne showDialog-Ref', async () => {
      // Sollte keinen Fehler werfen
      await expect(emitSave({ id: -1, name: 'Test' })).resolves.toBeUndefined();
    });
  });

  describe('emitDelete', () => {
    it('ruft store.deleteKindOfFabric auf', async () => {
      const { kindOfFabricApi } = await import('src/api/kindOfFabric');
      vi.mocked(kindOfFabricApi.deleteKindOfFabric).mockResolvedValue(1);

      const toDelete: KindOfFabric = { id: 1, name: 'Baumwolle' };
      await emitDelete(toDelete);

      expect(kindOfFabricApi.deleteKindOfFabric).toHaveBeenCalledWith(toDelete);
    });
  });
});