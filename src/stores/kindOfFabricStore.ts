// KindOfFabric Pinia store - manages kind-of-fabric state and CRUD operations.

import { acceptHMRUpdate, defineStore } from 'pinia';
import { debug, error } from '@tauri-apps/plugin-log';
import type { KindOfFabric } from 'src/types/kindOfFabric';
import { kindOfFabricApi } from 'src/api/kindOfFabric';

export const useKindOfFabricStore = defineStore('kindOfFabricStore', {
  state: () => ({
    /** Array of all kind-of-fabric entries loaded from the backend */
    kindOfFabrics: [] as KindOfFabric[],
    /** Whether a data-loading operation is in progress */
    isLoading: false,
    /** Whether a delete operation is in progress */
    isDeleting: false,
    /** Whether the data was loaded at least once (avoids redundant reloads). */
    loaded: false,
    /** Error message from the last failed operation, or null */
    hasError: null as string | null,
  }),
  getters: {
    /**
     * Find a kind-of-fabric entry by its ID.
     * @param id - The ID to look up
     * @returns The matching KindOfFabric or undefined
     */
    getKindOfFabricById: (state) => {
      return (id: number): KindOfFabric | undefined => {
        const retVal = state.kindOfFabrics.find((k: KindOfFabric) => {
          return k.id == id;
        });
        return retVal;
      };
    },

    /**
     * Filter kind-of-fabric entries whose name contains the given string (case-insensitive).
     * @param filterName - The search string
     * @returns Array of matching KindOfFabric entries
     */
    filterKindOfFabricByName: (state) => {
      return (filterName: string): KindOfFabric[] => {
        return state.kindOfFabrics.filter((k) => {
          const lowerKey = k.name.toLowerCase();
          const retVal = lowerKey.includes(filterName.toLowerCase());
          return retVal;
        });
      };
    },
  },
  actions: {
    /**
     * Load all kind-of-fabric entries from the backend.
     * Updates the `kindOfFabrics` array and handles loading/error states.
     */
    async loadKindOfFabrics(force = false) {
      if (this.loaded && !force) return;
      this.isLoading = true;
      await debug('loading KindOfFabrics');
      try {
        await debug('waiting for KindOfFabrics');
        this.kindOfFabrics = await kindOfFabricApi.getAll();
        this.loaded = true;
      } catch (err) {
        this.hasError = err as string;
        await error(this.hasError);
      } finally {
        await debug('finish loading KindOfFabrics');
        this.isLoading = false;
      }
    },

    /**
     * Save (create or update) a kind-of-fabric entry.
     * Adds the saved entry to the store or updates it in-place.
     * @param kindOfFabric - The kind-of-fabric data to save
     */
    async saveKindOfFabric(kindOfFabric: KindOfFabric) {
      this.isLoading = true;
      await debug(`save KindOfFabric ${JSON.stringify(kindOfFabric)}`);
      try {
        await debug('wait to save KindOfFabric');
        const newKindOfFabric = await kindOfFabricApi.save(kindOfFabric);
        const idx = this.kindOfFabrics.findIndex((k) => k.id === newKindOfFabric.id);
        if (idx < 0) {
          this.kindOfFabrics.push(newKindOfFabric);
        } else {
          this.kindOfFabrics[idx] = { ...newKindOfFabric };
        }
      } catch (err) {
        this.hasError = err as string;
        await error(this.hasError);
      } finally {
        await debug('finish save KindOfFabric');
        this.isLoading = false;
      }
    },

    /**
     * Delete a kind-of-fabric entry by its ID and remove it from the store.
     * @param kindOfFabric - The kind-of-fabric to delete
     */
    async deleteKindOfFabric(kindOfFabric: KindOfFabric) {
      this.isDeleting = true;
      try {
        const retVal = await kindOfFabricApi.deleteKindOfFabric(kindOfFabric);
        await debug(`delete ${JSON.stringify(retVal)}`);
        const idx = this.kindOfFabrics.findIndex((k) => k.id === retVal);
        if (idx >= 0) {
          this.kindOfFabrics.splice(idx, 1);
        }
      } catch (e) {
        await error(`error: ${JSON.stringify(e)}`);
      } finally {
        this.isDeleting = false;
      }
    },
  },
});

if (import.meta.hot) {
  import.meta.hot.accept(acceptHMRUpdate(useKindOfFabricStore, import.meta.hot));
}
