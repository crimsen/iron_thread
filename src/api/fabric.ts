import { invoke } from '@tauri-apps/api/core';
import type { Fabric } from 'src/types/extendedFabric';

/** Result of deleting a fabric; `hidden` is true when it was only hidden (soft-deleted). */
export type FabricDeleteResult = { id: string; hidden: boolean };

export const fabricApi = {
  async getAll(): Promise<Fabric[]> {
    return await invoke<Fabric[]>('get_fabrics');
  },
  async getHidden(): Promise<Fabric[]> {
    return await invoke<Fabric[]>('get_hidden_fabrics');
  },
  async save(fabric: Fabric): Promise<Fabric> {
    if (typeof fabric.id != 'string') fabric.id = '';
    return await invoke<Fabric>('save_fabric', { fabricData: fabric });
  },
  async deleteFabric(fabric: Fabric): Promise<FabricDeleteResult | undefined> {
    try {
      return await invoke<FabricDeleteResult>('delete_fabric', { fabricId: fabric.id });
    } catch (e) {
      console.error('Fehler beim Löschen:', e);
    }
  },
  async restoreFabric(fabric: Fabric): Promise<string> {
    return await invoke<string>('restore_fabric', { fabricId: fabric.id });
  },
  async purgeHiddenUnused(): Promise<number> {
    return await invoke<number>('purge_hidden_unused_fabrics');
  },
};
