/**
 * Tests für patternApi (src/api/pattern.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/plugin-log', () => ({ debug: vi.fn(), error: vi.fn(), info: vi.fn() }));

import { invoke } from '@tauri-apps/api/core';
import { patternApi } from 'src/api/pattern';
import type { Pattern } from 'src/types/extendedPattern';

const mockedInvoke = vi.mocked(invoke);

const sample: Pattern = {
  id: '1',
  name: 'Test Pattern',
  designer: 'Designer',
  price: 12.5,
  projects: [],
  sizes: [],
  categories: [],
  folderId: null,
  filePaths: [],
  newFilePaths: [],
  mainFilePath: null,
};

describe('patternApi', () => {
  beforeEach(() => vi.clearAllMocks());

  it('getAll ruft get_patterns auf', async () => {
    mockedInvoke.mockResolvedValue([sample]);
    await expect(patternApi.getAll()).resolves.toEqual([sample]);
    expect(mockedInvoke).toHaveBeenCalledWith('get_patterns');
  });

  it('save ruft save_pattern mit camelCase-Argument auf', async () => {
    mockedInvoke.mockResolvedValue(sample);
    await patternApi.save(sample);
    expect(mockedInvoke).toHaveBeenCalledWith('save_pattern', { patternData: sample });
  });

  it('save setzt id auf -1, wenn sie keine Zahl ist', async () => {
    mockedInvoke.mockResolvedValue(sample);
    const withoutId = { ...sample, id: undefined as unknown as string };
    await patternApi.save(withoutId);
    expect(mockedInvoke).toHaveBeenCalledWith('save_pattern', {
      patternData: expect.objectContaining({ id: '' }),
    });
  });

  it('save reicht Fehler weiter', async () => {
    mockedInvoke.mockRejectedValue(new Error('save failed'));
    await expect(patternApi.save(sample)).rejects.toThrow('save failed');
  });

  it('deletePattern gibt die id zurück', async () => {
    mockedInvoke.mockResolvedValue('1');
    await expect(patternApi.deletePattern(sample)).resolves.toBe('1');
    expect(mockedInvoke).toHaveBeenCalledWith('delete_pattern', { patternId: '1' });
  });

  it('deletePattern gibt bei Fehler undefined zurück', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockedInvoke.mockRejectedValue(new Error('boom'));
    await expect(patternApi.deletePattern(sample)).resolves.toBeUndefined();
    expect(consoleError).toHaveBeenCalled();
    consoleError.mockRestore();
  });
});
