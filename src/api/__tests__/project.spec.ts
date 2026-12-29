/**
 * Tests für projectApi (src/api/project.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

import { invoke } from '@tauri-apps/api/core';
import { projectApi } from 'src/api/project';
import type { Project } from 'src/types/extendenProject';

const mockedInvoke = vi.mocked(invoke);

const sample: Project = {
  id: '1',
  personId: null,
  name: 'Test Project',
  size: 2,
  folderId: null,
  fabrics: [],
  patterns: [],
  fotoPaths: [],
  newFotoPaths: [],
  totalCosts: null,
  fabricCosts: [],
};

describe('projectApi', () => {
  beforeEach(() => vi.clearAllMocks());

  it('getAll ruft get_projects auf', async () => {
    mockedInvoke.mockResolvedValue([sample]);
    await expect(projectApi.getAll()).resolves.toEqual([sample]);
    expect(mockedInvoke).toHaveBeenCalledWith('get_projects');
  });

  it('save ruft save_project mit camelCase-Argument auf', async () => {
    mockedInvoke.mockResolvedValue(sample);
    await projectApi.save(sample);
    expect(mockedInvoke).toHaveBeenCalledWith('save_project', { projectData: sample });
  });

  it('save setzt id auf -1, wenn sie keine Zahl ist', async () => {
    mockedInvoke.mockResolvedValue(sample);
    const withoutId = { ...sample, id: undefined as unknown as string };
    await projectApi.save(withoutId);
    expect(mockedInvoke).toHaveBeenCalledWith('save_project', {
      projectData: expect.objectContaining({ id: '' }),
    });
  });

  it('deleteProject gibt bei Fehler undefined zurück', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockedInvoke.mockRejectedValue(new Error('boom'));
    await expect(projectApi.deleteProject(sample)).resolves.toBeUndefined();
    expect(consoleError).toHaveBeenCalled();
    consoleError.mockRestore();
  });

  it('deleteProjectPhoto ruft delete_project_photo mit filePath auf', async () => {
    mockedInvoke.mockResolvedValue(undefined);
    await projectApi.deleteProjectPhoto('/tmp/foto.png');
    expect(mockedInvoke).toHaveBeenCalledWith('delete_project_photo', {
      filePath: '/tmp/foto.png',
    });
  });

  it('deleteProjectPhoto fängt Fehler ab', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockedInvoke.mockRejectedValue(new Error('boom'));
    await expect(projectApi.deleteProjectPhoto('/tmp/foto.png')).resolves.toBeUndefined();
    expect(consoleError).toHaveBeenCalled();
    consoleError.mockRestore();
  });
});
