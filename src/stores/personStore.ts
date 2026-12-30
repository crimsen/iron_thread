import { acceptHMRUpdate, defineStore } from 'pinia';
import { personApi } from 'src/api/person';
import { useProjectStore } from 'src/stores/projectStore';
import type { Person } from 'src/types/extendedPerson';
import { error } from '@tauri-apps/plugin-log';
export const usePersonStore = defineStore('personStore', {
  state: () => ({
    persons: [] as Person[],
    isLoading: false,
    isSaving: false,
    isDeleting: false,
    loaded: false,
    hasError: null as string | null,
  }),
  actions: {
    async loadPersons(force = false) {
      if (this.loaded && !force) return;
      this.isLoading = true;
      try {
        this.persons = await personApi.getAll();
        this.loaded = true;
        this.hasError = null;
      } catch (e) {
        this.hasError = String(e);
        await error(this.hasError);
      } finally {
        this.isLoading = false;
      }
    },
    async savePerson(person: Person) {
      this.isSaving = true;
      try {
        const saved = await personApi.save(person);
        const i = this.persons.findIndex((p) => p.id === saved.id);
        if (i < 0) this.persons.push(saved);
        else this.persons[i] = saved;
        return saved;
      } catch (e) {
        this.hasError = String(e);
        await error(this.hasError);
        throw e;
      } finally {
        this.isSaving = false;
      }
    },
    async deletePerson(person: Person) {
      this.isDeleting = true;
      try {
        const id = await personApi.deletePerson(person.id);
        this.persons = this.persons.filter((p) => p.id !== id);
        // The backend clears project links; mirror that in the loaded project store
        // so a later project save cannot re-send the deleted person id.
        const projectStore = useProjectStore();
        projectStore.projects = projectStore.projects.map((p) =>
          p.personId === id ? { ...p, personId: null } : p,
        );
      } catch (e) {
        this.hasError = String(e);
        await error(this.hasError);
        throw e;
      } finally {
        this.isDeleting = false;
      }
    },
  },
});
if (import.meta.hot) import.meta.hot.accept(acceptHMRUpdate(usePersonStore, import.meta.hot));
