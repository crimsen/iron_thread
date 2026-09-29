import { acceptHMRUpdate, defineStore } from 'pinia';
import { fabricApi } from 'src/api/fabric';
import type { Fabric } from 'src/types/extendedFabric';
import { debug, error } from '@tauri-apps/plugin-log';

export const useFabricStore = defineStore('fabricStore', {
  state: () => ({
    fabrics: [] as Fabric[],
    isLoading: false,
    isSaving: false,
    isDeleting: false,
    hasError: null as string | null,
  }),
  actions: {
    async loadFabrics() {
      this.isLoading = true;
      await debug('loading Fabrics');
      try {
        await debug('waiting for Fabrics');
        this.fabrics = await fabricApi.getAll();
      } catch (err) {
        this.hasError = err as string;
        await error(this.hasError);
      } finally {
        await debug('finish loading Fabrics');
        this.isLoading = false;
      }
    },
    async saveFabric(fabric: Fabric) {
      this.isSaving = true;
      await debug(`save Fabric ${JSON.stringify(fabric)}`);
      try {
        await debug('wait to save Fabric');
        const newFabric = await fabricApi.save(fabric);
        const idx = this.fabrics.findIndex((f) => f.id == newFabric.id);
        if (idx < 0) {
          this.fabrics.push(newFabric);
        } else {
          this.fabrics[idx] = { ...newFabric };
        }
      } catch (err) {
        this.hasError = err as string;
        await error(this.hasError);
      } finally {
        await debug('finish save Fabric');
        this.isSaving = false;
      }
    },
    async deleteFabric(fabric: Fabric) {
      this.isDeleting = true;
      try {
        const retVal = await fabricApi.deleteFabric(fabric);
        await debug(`delete ${JSON.stringify(retVal)}`);
        const idx = this.fabrics.findIndex((f) => f.id == retVal);
        if (idx >= 0) {
          this.fabrics.splice(idx, 1);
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
  import.meta.hot.accept(acceptHMRUpdate(useFabricStore, import.meta.hot));
}
