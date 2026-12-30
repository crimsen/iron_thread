/**
 * Tests für den personStore (Laden, Speichern, Löschen inklusive
 * Bereinigung der Projekt-Verknüpfung).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';

vi.mock('src/api/person', () => ({
  personApi: {
    getAll: vi.fn(),
    save: vi.fn(),
    deletePerson: vi.fn(),
  },
}));
vi.mock('@tauri-apps/plugin-log', () => ({ debug: vi.fn(), error: vi.fn() }));

import { personApi } from 'src/api/person';
import { usePersonStore } from 'src/stores/personStore';
import { useProjectStore } from 'src/stores/projectStore';
import type { Person } from 'src/types/extendedPerson';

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

describe('personStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it('lädt Personen und aktualisiert gespeicherte Einträge', async () => {
    vi.mocked(personApi.getAll).mockResolvedValue([sample]);
    const store = usePersonStore();
    await store.loadPersons();
    expect(store.persons).toEqual([sample]);

    const updated = { ...sample, name: 'Anna B' };
    vi.mocked(personApi.save).mockResolvedValue(updated);
    await store.savePerson({ ...sample, name: 'Anna B' });
    expect(store.persons).toEqual([updated]);
    expect(store.isSaving).toBe(false);
  });

  it('entfernt beim Löschen die Person und leert Projekt-Verweise', async () => {
    vi.mocked(personApi.deletePerson).mockResolvedValue('pe1');
    const store = usePersonStore();
    const projectStore = useProjectStore();
    store.persons = [{ ...sample }];
    projectStore.projects = [
      {
        id: 'pr1',
        name: 'Kleid',
        size: null,
        personId: 'pe1',
        folderId: null,
        fabrics: [],
        patterns: [],
        fotoPaths: [],
        fabricCosts: [],
      },
    ];

    await store.deletePerson(sample);

    expect(store.persons).toEqual([]);
    expect(projectStore.projects[0]!.personId).toBeNull();
    expect(store.isDeleting).toBe(false);
  });
});
