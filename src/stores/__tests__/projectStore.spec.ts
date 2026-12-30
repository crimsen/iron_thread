/**
 * Tests für den projectStore (Pinia).
 *
 * Prüft das korrekte Setzen des isLoading-Flags während der
 * asynchronen Operationen loadProjects, saveProject und deleteProject.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';
import { useProjectStore } from 'src/stores/projectStore';
import { useFabricXProject } from 'src/stores/fabricXProject';
import type { Project } from 'src/types/extendenProject';
import type { FabricXProject } from 'src/types/fabricXProject';

// API-Mocks
const { mockGetAll, mockSave, mockDelete, mockGetUsage } = vi.hoisted(() => ({
  mockGetAll: vi.fn().mockResolvedValue([] as Project[]),
  mockSave: vi.fn(),
  mockDelete: vi.fn(),
  mockGetUsage: vi.fn(),
}));

vi.mock('src/api/fabricXProject', () => ({
  fabricXProjectApi: { getAll: mockGetUsage },
}));

vi.mock('src/api/project', () => ({
  projectApi: {
    getAll: mockGetAll,
    save: mockSave,
    deleteProject: mockDelete,
  },
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

const sampleProject: Project = {
  id: '',
  personId: null,
  folderId: null,
  name: 'New Project',
  size: null,
  fabrics: [],
  patterns: [],
  fotoPaths: [],
  newFotoPaths: [],
  totalCosts: null,
  fabricCosts: [],
};

describe('projectStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    mockGetUsage.mockResolvedValue([]);
  });

  describe('loadProjects', () => {
    it('setzt isLoading am Anfang auf true und am Ende auf false', async () => {
      const store = useProjectStore();
      expect(store.isLoading).toBe(false);

      // Promise, der nicht sofort aufgelöst wird
      mockGetAll.mockResolvedValue([]);

      const loadPromise = store.loadProjects();

      // Während des Ladevorgangs
      expect(store.isLoading).toBe(true);

      await loadPromise;

      // Nach Beendigung
      expect(store.isLoading).toBe(false);
    });

    it('setzt isLoading zurück auf false bei Fehler', async () => {
      const store = useProjectStore();
      mockGetAll.mockRejectedValue('Network Error');

      await store.loadProjects();

      expect(store.isLoading).toBe(false);
      expect(store.hasError).toBe('Network Error');
    });

    it('lädt Projekte erfolgreich', async () => {
      const store = useProjectStore();
      const projects = [
        { ...sampleProject, id: '1', name: 'Project 1' },
        { ...sampleProject, id: '2', name: 'Project 2' },
      ];
      mockGetAll.mockResolvedValue(projects);

      await store.loadProjects();

      expect(store.projects).toHaveLength(2);
      expect(store.projects[0]!.name).toBe('Project 1');
      expect(store.projects[1]!.name).toBe('Project 2');
    });
  });

  describe('saveProject', () => {
    it('setzt isLoading während des Speicherns', async () => {
      const store = useProjectStore();
      const savedProject = { ...sampleProject, id: '1' };
      mockSave.mockResolvedValue(savedProject);

      expect(store.isLoading).toBe(false);

      const savePromise = store.saveProject(sampleProject);
      expect(store.isLoading).toBe(true);

      await savePromise;
      expect(store.isLoading).toBe(false);
    });

    it('fügt neue Projekte zur Liste hinzu', async () => {
      const store = useProjectStore();
      const savedProject = { ...sampleProject, id: '1', name: 'New Project' };
      mockSave.mockResolvedValue(savedProject);

      await store.saveProject(sampleProject);

      expect(store.projects).toHaveLength(1);
      expect(store.projects[0]!.id).toBe('1');
    });

    it('aktualisiert vorhandene Projekte in der Liste', async () => {
      const store = useProjectStore();
      store.projects = [{ ...sampleProject, id: '1', name: 'Old Name' }];

      const updatedProject = { ...sampleProject, id: '1', name: 'Updated Name' };
      mockSave.mockResolvedValue(updatedProject);

      await store.saveProject(updatedProject);

      expect(store.projects).toHaveLength(1);
      expect(store.projects[0]!.name).toBe('Updated Name');
    });

    it('setzt isLoading bei Fehler zurück', async () => {
      const store = useProjectStore();
      mockSave.mockRejectedValue('Save Error');

      await store.saveProject(sampleProject);

      expect(store.isLoading).toBe(false);
      expect(store.hasError).toBe('Save Error');
    });
  });

  describe('deleteProject', () => {
    it('setzt isLoading während des Löschens', async () => {
      const store = useProjectStore();
      const project = { ...sampleProject, id: '1' };
      mockDelete.mockResolvedValue(undefined);

      expect(store.isLoading).toBe(false);

      const deletePromise = store.deleteProject(project);
      expect(store.isLoading).toBe(true);

      await deletePromise;
      expect(store.isLoading).toBe(false);
    });

    it('entfernt das gelöschte Projekt aus der Liste', async () => {
      const store = useProjectStore();
      store.projects = [
        { ...sampleProject, id: '1', name: 'A' },
        { ...sampleProject, id: '2', name: 'B' },
      ];
      mockDelete.mockResolvedValue(undefined);

      await store.deleteProject({ ...sampleProject, id: '1' });

      expect(store.projects).toHaveLength(1);
      expect(store.projects[0]!.id).toBe('2');
    });

    it('setzt isLoading bei Fehler zurück', async () => {
      const store = useProjectStore();
      mockDelete.mockRejectedValue('Delete Error');

      await store.deleteProject({ ...sampleProject, id: '1' });

      expect(store.isLoading).toBe(false);
      expect(store.hasError).toBe('Delete Error');
    });
  });

  describe('Verbrauchs-Cache nach Projektänderungen', () => {
    it.each([
      { name: 'Menge erhöhen', initial: 1, next: 3, create: false, remove: false },
      { name: 'Menge verringern', initial: 3, next: 1, create: false, remove: false },
      { name: 'Zuordnung hinzufügen', initial: 0, next: 2, create: false, remove: false },
      { name: 'Zuordnung entfernen', initial: 2, next: 0, create: false, remove: false },
      { name: 'Projekt anlegen', initial: 0, next: 2, create: true, remove: false },
      { name: 'Projekt löschen', initial: 2, next: 0, create: false, remove: true },
    ])(
      '$name aktualisiert Verbrauch und Rest trotz loaded=true',
      async ({ initial, next, create, remove }) => {
        const store = useProjectStore();
        const usage = useFabricXProject();
        const project = {
          ...sampleProject,
          id: '1',
          fabrics: initial ? [{ fabricId: '1', length: initial }] : [],
        };
        store.projects = create ? [] : [project];
        // Ein weiteres Projekt verbraucht denselben Stoff und muss erhalten bleiben.
        const otherUsage = { fabricId: '1', projectId: '2', fabricLength: 1 };
        let backendUsage: FabricXProject[] = [
          otherUsage,
          ...(initial ? [{ fabricId: '1', projectId: '1', fabricLength: initial }] : []),
        ];
        mockGetUsage.mockImplementation(async () => backendUsage);
        await usage.loadingFabricXProject();
        expect(usage.loaded).toBe(true);
        expect(usage.getUsageByFabricId('1')).toBe(initial + 1);
        expect(10 - usage.getUsageByFabricId('1')).toBe(9 - initial);

        const savedProject = {
          ...project,
          fabrics: next ? [{ fabricId: '1', length: next }] : [],
        };
        const persistUsage = () => {
          backendUsage = [
            otherUsage,
            ...(next ? [{ fabricId: '1', projectId: '1', fabricLength: next }] : []),
          ];
        };
        mockSave.mockImplementation(async () => {
          persistUsage();
          return savedProject;
        });
        mockDelete.mockImplementation(async () => {
          persistUsage();
        });

        if (remove) {
          await store.deleteProject(project);
        } else {
          await store.saveProject({ ...savedProject, id: create ? '' : '1' });
        }

        expect(usage.getUsageByFabricId('1')).toBe(next + 1);
        expect(10 - usage.getUsageByFabricId('1')).toBe(9 - next);
        expect(mockGetUsage).toHaveBeenCalledTimes(2);
        expect(store.projects).toEqual(remove ? [] : [savedProject]);
        expect(store.isLoading).toBe(false);
      },
    );

    it.each(['save', 'delete'] as const)(
      'lädt bei fehlgeschlagenem %s nicht neu',
      async (action) => {
        const store = useProjectStore();
        const usage = useFabricXProject();
        const project = { ...sampleProject, id: '1' };
        store.projects = [project];
        mockGetUsage.mockResolvedValue([{ fabricId: '1', projectId: '1', fabricLength: 2 }]);
        await usage.loadingFabricXProject();
        mockSave.mockRejectedValue('API Error');
        mockDelete.mockRejectedValue('API Error');

        if (action === 'save') {
          await store.saveProject(project);
        } else {
          await store.deleteProject(project);
        }

        expect(mockGetUsage).toHaveBeenCalledTimes(1);
        expect(usage.getUsageByFabricId('1')).toBe(2);
        expect(store.projects).toEqual([project]);
        expect(store.hasError).toBe('API Error');
        expect(store.isLoading).toBe(false);
      },
    );
  });
});
