/**
 * Tests für personApi (src/api/person.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/plugin-log', () => ({ debug: vi.fn(), error: vi.fn(), info: vi.fn() }));

import { invoke } from '@tauri-apps/api/core';
import { personApi } from 'src/api/person';
import type { Person } from 'src/types/extendedPerson';

const mockedInvoke = vi.mocked(invoke);

const sample: Person = {
  id: 'pe1',
  name: 'Anna',
  notes: null,
  folderId: null,
  measurements: { height: 1.7 },
  fotoPath: null,
  fotoPreviewPath: null,
  newFotoPath: null,
};

describe('personApi', () => {
  beforeEach(() => vi.clearAllMocks());

  it('getAll ruft get_persons auf', async () => {
    mockedInvoke.mockResolvedValue([sample]);
    await expect(personApi.getAll()).resolves.toEqual([sample]);
    expect(mockedInvoke).toHaveBeenCalledWith('get_persons');
  });

  it('save ruft save_person mit personData auf', async () => {
    mockedInvoke.mockResolvedValue(sample);
    await expect(personApi.save(sample)).resolves.toEqual(sample);
    expect(mockedInvoke).toHaveBeenCalledWith('save_person', { personData: sample });
  });

  it('deletePerson ruft delete_person mit personId auf', async () => {
    mockedInvoke.mockResolvedValue('pe1');
    await expect(personApi.deletePerson('pe1')).resolves.toBe('pe1');
    expect(mockedInvoke).toHaveBeenCalledWith('delete_person', { personId: 'pe1' });
  });
});
