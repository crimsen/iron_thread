/**
 * KindOfFabric API - communicates with Tauri backend for kind-of-fabric CRUD operations.
 */

import { invoke } from '@tauri-apps/api/core';
import type { KindOfFabric } from 'src/types/kindOfFabric.ts';

/**
 * KindOfFabric API providing CRUD operations via Tauri invoke commands.
 *
 * @remarks
 * All methods return Promises that resolve to KindOfFabric objects or IDs.
 */
export const kindOfFabricApi = {
  /**
   * Fetch all kind-of-fabric entries from the backend.
   * @returns Promise resolving to an array of KindOfFabric objects
   */
  async getAll(): Promise<KindOfFabric[]> {
    return await invoke<KindOfFabric[]>('get_kind_of_fabrics');
  },

  /**
   * Save (create or update) a kind-of-fabric entry.
   * If the ID is -1 or not a number, a new entry is created.
   * Otherwise, the existing entry is updated.
   *
   * @param kindOfFabric - The kind-of-fabric data to save
   * @returns Promise resolving to the saved KindOfFabric with generated ID
   */
  async save(kindOfFabric: KindOfFabric): Promise<KindOfFabric> {
    if (typeof kindOfFabric.id != 'number') kindOfFabric.id = -1;
    return await invoke<KindOfFabric>('save_kind_of_fabric', {
      kindOfFabricData: kindOfFabric,
    });
  },

  /**
   * Delete a kind-of-fabric entry by its ID.
   * @param kindOfFabric - The kind-of-fabric to delete (only the ID is used)
   * @returns Promise resolving to the deleted entry's ID, or undefined on error
   */
  async deleteKindOfFabric(kindOfFabric: KindOfFabric): Promise<number | undefined> {
    try {
      const retVal: number = await invoke('delete_kind_of_fabric', {
        kindOfFabricId: kindOfFabric.id,
      });
      return retVal;
    } catch (e) {
      console.error('Fehler beim Löschen der Stoffart:', e);
    }
  },
};
