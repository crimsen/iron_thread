/**
 * Tests für die Fabric-Modelle (src/components/fabrics/models.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { ref } from 'vue';
import { setActivePinia, createPinia } from 'pinia';
import {
  schema,
  emptyFabric,
  emitCancel,
  emitSave,
  emitDelete,
} from 'src/components/fabrics/models';
import type { Fabric } from 'src/types/extendedFabric';

vi.mock('src/api/fabric', () => ({
  fabricApi: { getAll: vi.fn(), save: vi.fn(), deleteFabric: vi.fn() },
}));
vi.mock('@tauri-apps/plugin-log', () => ({ debug: vi.fn(), error: vi.fn(), info: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), convertFileSrc: vi.fn() }));

describe('Fabric Models', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it('schema enthält alle Fabric-Formularfelder', () => {
    expect(schema).toHaveLength(9);
    const keys = schema.map((f) => f.key);
    expect(keys).toContain('name');
    expect(keys).toContain('kindOfFabricId');
    expect(keys).toContain('totalCosts');
    expect(keys).toContain('costs');
  });

  it('emptyFabric hat id -1 und leere Felder', () => {
    expect(emptyFabric.id).toBe('');
    expect(emptyFabric.name).toBeNull();
    expect(emptyFabric.projects).toEqual([]);
  });

  it('emitCancel setzt modifyFabric und showDialog zurück', () => {
    const modifyFabric = ref<Fabric | undefined>(emptyFabric);
    const showDialog = ref(true);
    emitCancel(modifyFabric, showDialog);
    expect(modifyFabric.value).toBeUndefined();
    expect(showDialog.value).toBe(false);
  });

  it('emitSave speichert über die fabricApi und schließt den Dialog', async () => {
    const { fabricApi } = await import('src/api/fabric');
    const saved: Fabric = { ...emptyFabric, id: '1', name: 'Baumwolle' };
    vi.mocked(fabricApi.save).mockResolvedValue(saved);

    const showDialog = ref(true);
    await emitSave(saved, showDialog);

    expect(fabricApi.save).toHaveBeenCalledWith(saved);
    expect(showDialog.value).toBe(false);
  });

  it('emitDelete löscht über die fabricApi', async () => {
    const { fabricApi } = await import('src/api/fabric');
    vi.mocked(fabricApi.deleteFabric).mockResolvedValue({ id: '1', hidden: false });
    const target: Fabric = { ...emptyFabric, id: '1', name: 'Baumwolle' };

    const hidden = await emitDelete(target);

    expect(fabricApi.deleteFabric).toHaveBeenCalledWith(target);
    expect(hidden).toBe(false);
  });
});
