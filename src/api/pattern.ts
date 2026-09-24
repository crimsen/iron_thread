/**
 * Pattern API - communicates with Tauri backend for pattern CRUD operations.
 */

import { invoke } from '@tauri-apps/api/core';
import { debug, error } from '@tauri-apps/plugin-log';
import type { Pattern } from 'src/types/extendedPattern';

/**
 * Pattern API providing CRUD operations via Tauri invoke commands.
 *
 * @remarks
 * All methods return Promises that resolve to Pattern objects.
 * The backend handles file upload (PDFs) and project assignment sync.
 */
export const patternApi = {
  /**
   * Fetch all patterns with their associated files and project assignments.
   * @returns Promise resolving to an array of extended Pattern objects
   */
  async getAll(): Promise<Pattern[]> {
    await debug('patternApi.getAll: fetching all patterns');
    return await invoke<Pattern[]>('get_patterns');
  },

  /**
   * Save (create or update) a pattern.
   * If the pattern ID is -1, a new pattern is created.
   * Otherwise, the existing pattern is updated.
   *
   * @param pattern - The pattern data to save (may include fileData for PDF upload)
   * @returns Promise resolving to the saved Pattern with generated ID and file paths
   */
  async save(pattern: Pattern): Promise<Pattern> {
    await debug(
      `patternApi.save: saving pattern id=${pattern.id}, hasFileData=${pattern.fileData ? 'yes' : 'no'}, fileDataLength=${pattern.fileData ? pattern.fileData.length : 0}`,
    );
    if (typeof pattern.id !== 'number') pattern.id = -1;
    try {
      const result = await invoke<Pattern>('save_pattern', {
        patternData: pattern,
      });
      await debug(
        `patternApi.save: success, returned id=${result.id}, filePaths=${JSON.stringify(result.filePaths)}`,
      );
      return result;
    } catch (e) {
      await error(`patternApi.save: error: ${JSON.stringify(e)}`);
      throw e;
    }
  },

  /**
   * Delete a pattern by its ID.
   * @param pattern - The pattern to delete (only the ID is used)
   * @returns Promise resolving to the deleted pattern's ID, or undefined on error
   */
  async deletePattern(pattern: Pattern): Promise<number | undefined> {
    try {
      await debug(`patternApi.deletePattern: deleting pattern id=${pattern.id}`);
      const retVal: number = await invoke('delete_pattern', {
        patternId: pattern.id,
      });
      await debug(`patternApi.deletePattern: deleted pattern id=${retVal}`);
      return retVal;
    } catch (e) {
      await error(`patternApi.deletePattern: error: ${JSON.stringify(e)}`);
      console.error('Fehler beim Löschen:', e);
    }
  },
};
