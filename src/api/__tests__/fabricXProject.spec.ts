/**
 * Tests für fabricXProjectApi (src/api/fabricXProject.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

import { invoke } from '@tauri-apps/api/core';
import { fabricXProjectApi } from 'src/api/fabricXProject';
import type { FabricXProject } from 'src/types/fabricXProject';

const mockedInvoke = vi.mocked(invoke);

const link: FabricXProject = { fabricId: '1', projectId: '2', fabricLength: 1.5 };

describe('fabricXProjectApi', () => {
  beforeEach(() => vi.clearAllMocks());

  it('getAll ruft get_fabric_x_projects auf', async () => {
    mockedInvoke.mockResolvedValue([link]);
    await expect(fabricXProjectApi.getAll()).resolves.toEqual([link]);
    expect(mockedInvoke).toHaveBeenCalledWith('get_fabric_x_projects');
  });

  it('save ruft save_fabric_x_project mit camelCase-Argument auf', async () => {
    mockedInvoke.mockResolvedValue(link);
    await fabricXProjectApi.save(link);
    expect(mockedInvoke).toHaveBeenCalledWith('save_fabric_x_project', {
      fabricXProjectData: link,
    });
  });
});
