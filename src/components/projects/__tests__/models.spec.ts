/**
 * Tests für die Project-Modelle (src/components/projects/models.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { ref } from 'vue';
import { setActivePinia, createPinia } from 'pinia';
import {
  schema,
  emptyProject,
  emitCancel,
  emitSave,
  emitDelete,
} from 'src/components/projects/models';
import type { Project } from 'src/types/extendenProject';

vi.mock('src/api/project', () => ({
  projectApi: {
    getAll: vi.fn(),
    save: vi.fn(),
    deleteProject: vi.fn(),
    deleteProjectPhoto: vi.fn(),
  },
}));
vi.mock('@tauri-apps/plugin-log', () => ({ debug: vi.fn(), error: vi.fn(), info: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), convertFileSrc: vi.fn() }));

describe('Project Models', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it('schema enthält Projekt-Formularfelder inkl. Fabrics und Patterns', () => {
    expect(schema).toHaveLength(8);
    const keys = schema.map((f) => f.key);
    expect(keys).toContain('personId');
    expect(keys).toContain('fabrics');
    expect(keys).toContain('fabricCosts');
    expect(keys).toContain('patterns');
    expect(keys).toContain('fotoPaths');
    expect(keys).toContain('notes');
  });

  it('emptyProject hat sinnvolle Standardwerte', () => {
    expect(emptyProject.id).toBe('');
    expect(emptyProject.name).toBe('');
    expect(emptyProject.fabrics).toEqual([]);
    expect(emptyProject.patterns).toEqual([]);
    expect(emptyProject.fabricCosts).toEqual([]);
    expect(emptyProject.notes).toBeNull();
  });

  it('emitCancel setzt modifyProject und showDialog zurück', () => {
    const modifyProject = ref<Project | undefined>(emptyProject);
    const showDialog = ref(true);
    emitCancel(modifyProject, showDialog);
    expect(modifyProject.value).toBeUndefined();
    expect(showDialog.value).toBe(false);
  });

  it('emitSave speichert über projectStore und schließt den Dialog', async () => {
    const { projectApi } = await import('src/api/project');
    const saved: Project = { ...emptyProject, id: '1' };
    vi.mocked(projectApi.save).mockResolvedValue(saved);

    const showDialog = ref(true);
    await emitSave(saved, undefined, showDialog);

    expect(projectApi.save).toHaveBeenCalledWith(saved);
    expect(showDialog.value).toBe(false);
  });

  it('emitDelete löscht über projectStore', async () => {
    const { projectApi } = await import('src/api/project');
    vi.mocked(projectApi.deleteProject).mockResolvedValue(undefined);
    const target: Project = { ...emptyProject, id: '1' };

    await emitDelete(target);

    expect(projectApi.deleteProject).toHaveBeenCalledWith(target);
  });
});
