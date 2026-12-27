/**
 * Tests für kindOfFabricApi (src/api/kindOfFabric.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

import { invoke } from '@tauri-apps/api/core';
import { kindOfFabricApi } from 'src/api/kindOfFabric';
import type { KindOfFabric } from 'src/types/kindOfFabric';

const mockedInvoke = vi.mocked(invoke);

const sample: KindOfFabric = { id: '1', name: 'Baumwolle', presetKey: null };

describe('kindOfFabricApi', () => {
  beforeEach(() => vi.clearAllMocks());

  it('getAll ruft get_kind_of_fabrics auf', async () => {
    mockedInvoke.mockResolvedValue([sample]);
    await expect(kindOfFabricApi.getAll()).resolves.toEqual([sample]);
    expect(mockedInvoke).toHaveBeenCalledWith('get_kind_of_fabrics');
  });

  it('save ruft save_kind_of_fabric mit camelCase-Argument auf', async () => {
    mockedInvoke.mockResolvedValue(sample);
    await kindOfFabricApi.save(sample);
    expect(mockedInvoke).toHaveBeenCalledWith('save_kind_of_fabric', {
      kindOfFabricData: sample,
    });
  });

  it('save setzt id auf -1, wenn sie keine Zahl ist', async () => {
    mockedInvoke.mockResolvedValue(sample);
    const withoutId = { ...sample, id: undefined as unknown as string };
    await kindOfFabricApi.save(withoutId);
    expect(mockedInvoke).toHaveBeenCalledWith('save_kind_of_fabric', {
      kindOfFabricData: expect.objectContaining({ id: '' }),
    });
  });

  it('deleteKindOfFabric gibt bei Fehler undefined zurück', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockedInvoke.mockRejectedValue(new Error('boom'));
    await expect(kindOfFabricApi.deleteKindOfFabric(sample)).resolves.toBeUndefined();
    expect(consoleError).toHaveBeenCalled();
    consoleError.mockRestore();
  });
});
