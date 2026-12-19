import { acceptHMRUpdate, defineStore } from 'pinia';
import { fabricApi } from 'src/api/fabric';
import type { Fabric } from 'src/types/extendedFabric';
import { useSettingsStore } from 'src/stores/settingsStore';
import { debug, error } from '@tauri-apps/plugin-log';

export const useFabricStore = defineStore('fabricStore', {
  state: () => ({
    /** Visible fabrics. */
    fabrics: [] as Fabric[],
    /** Hidden (soft-deleted) fabrics that are still used by projects ("trash"). */
    hiddenFabrics: [] as Fabric[],
    isLoading: false,
    isSaving: false,
    isDeleting: false,
    /** Whether fabrics were loaded at least once (avoids redundant reloads). */
    loaded: false,
    hasError: null as string | null,
  }),
  actions: {
    async loadFabrics(force = false) {
      if (this.loaded && !force) return;
      this.isLoading = true;
      await debug('loading Fabrics');
      try {
        // Purge hidden fabrics that are no longer used (optional setting).
        if (useSettingsStore().autoDeleteUnusedFabrics) {
          await fabricApi.purgeHiddenUnused().catch(() => 0);
        }
        await debug('waiting for Fabrics');
        [this.fabrics, this.hiddenFabrics] = await Promise.all([
          fabricApi.getAll(),
          fabricApi.getHidden(),
        ]);
        this.loaded = true;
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
    /**
     * Delete a fabric. The backend hides it when it is still used by a project
     * and deletes it permanently otherwise. Returns whether it was only hidden.
     */
    async deleteFabric(fabric: Fabric): Promise<boolean> {
      this.isDeleting = true;
      try {
        const result = await fabricApi.deleteFabric(fabric);
        await debug(`delete ${JSON.stringify(result)}`);
        const idx = this.fabrics.findIndex((f) => f.id == fabric.id);
        if (idx >= 0) this.fabrics.splice(idx, 1);
        if (result?.hidden) {
          this.hiddenFabrics.push({ ...fabric, hidden: true });
        }
        return result?.hidden ?? false;
      } catch (e) {
        await error(`error: ${JSON.stringify(e)}`);
        return false;
      } finally {
        this.isDeleting = false;
      }
    },
    /** Restore a hidden fabric (remove it from the "trash"). */
    async restoreFabric(fabric: Fabric) {
      try {
        await fabricApi.restoreFabric(fabric);
        const idx = this.hiddenFabrics.findIndex((f) => f.id == fabric.id);
        if (idx >= 0) this.hiddenFabrics.splice(idx, 1);
        this.fabrics.push({ ...fabric, hidden: false });
      } catch (e) {
        await error(`error: ${JSON.stringify(e)}`);
      }
    },
  },
});

if (import.meta.hot) {
  import.meta.hot.accept(acceptHMRUpdate(useFabricStore, import.meta.hot));
}
