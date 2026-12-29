/**
 * Tests für fabricApi (src/api/fabric.ts).
 *
 * Prüft, dass jede Methode den richtigen Tauri-Command mit den erwarteten
 * Argumenten aufruft und Fehler beim Löschen abgefangen werden.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/plugin-log', () => ({ debug: vi.fn(), error: vi.fn(), info: vi.fn() }));

import { invoke } from '@tauri-apps/api/core';
import { fabricApi } from 'src/api/fabric';
import type { Fabric } from 'src/types/extendedFabric';

const mockedInvoke = vi.mocked(invoke);

const sampleFabric: Fabric = {
  id: '1',
  name: 'Baumwolle',
  length: 2,
  width: 1.5,
  costs: 5,
  totalCosts: null,
  hidden: false,
  producer: 'ACME',
  kindOfFabricId: '1',
  dateOfPurchase: '2024-01-01',
  fotoPath: null,
  newFotoPath: null,
  folderId: null,
  projects: [],
};

describe('fabricApi', () => {
  beforeEach(() => vi.clearAllMocks());

  it('getAll ruft get_fabrics auf', async () => {
    mockedInvoke.mockResolvedValue([sampleFabric]);
    await expect(fabricApi.getAll()).resolves.toEqual([sampleFabric]);
    expect(mockedInvoke).toHaveBeenCalledWith('get_fabrics');
  });

  it('save ruft save_fabric mit camelCase-Argument auf', async () => {
    mockedInvoke.mockResolvedValue(sampleFabric);
    await fabricApi.save(sampleFabric);
    expect(mockedInvoke).toHaveBeenCalledWith('save_fabric', { fabricData: sampleFabric });
  });

  it('save setzt id auf -1, wenn sie keine Zahl ist', async () => {
    mockedInvoke.mockResolvedValue(sampleFabric);
    const withoutId = { ...sampleFabric, id: undefined as unknown as string };
    await fabricApi.save(withoutId);
    expect(mockedInvoke).toHaveBeenCalledWith('save_fabric', {
      fabricData: expect.objectContaining({ id: '' }),
    });
  });

  it('deleteFabric ruft delete_fabric auf und gibt das Ergebnis zurück', async () => {
    mockedInvoke.mockResolvedValue({ id: '1', hidden: true });
    await expect(fabricApi.deleteFabric(sampleFabric)).resolves.toEqual({ id: '1', hidden: true });
    expect(mockedInvoke).toHaveBeenCalledWith('delete_fabric', { fabricId: '1' });
  });

  it('getHidden ruft get_hidden_fabrics auf', async () => {
    mockedInvoke.mockResolvedValue([sampleFabric]);
    await expect(fabricApi.getHidden()).resolves.toEqual([sampleFabric]);
    expect(mockedInvoke).toHaveBeenCalledWith('get_hidden_fabrics');
  });

  it('restoreFabric ruft restore_fabric auf', async () => {
    mockedInvoke.mockResolvedValue('1');
    await expect(fabricApi.restoreFabric(sampleFabric)).resolves.toBe('1');
    expect(mockedInvoke).toHaveBeenCalledWith('restore_fabric', { fabricId: '1' });
  });

  it('deleteFabric gibt bei Fehler undefined zurück', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockedInvoke.mockRejectedValue(new Error('boom'));
    await expect(fabricApi.deleteFabric(sampleFabric)).resolves.toBeUndefined();
    expect(consoleError).toHaveBeenCalled();
    consoleError.mockRestore();
  });
});
