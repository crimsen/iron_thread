// Pattern API - communicates with Tauri backend for pattern CRUD operations.

import { invoke } from '@tauri-apps/api/core';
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
    if (typeof pattern.id !== 'number') pattern.id = -1;
    return await invoke<Pattern>('save_pattern', { patternData: pattern });
  },

  /**
   * Delete a pattern by its ID.
   * @param pattern - The pattern to delete (only the ID is used)
   * @returns Promise resolving to the deleted pattern's ID, or undefined on error
   */
  async deletePattern(pattern: Pattern): Promise<number | undefined> {
    try {
      const retVal: number = await invoke('delete_pattern', { patternId: pattern.id });
      return retVal;
    } catch (e) {
      console.error('Fehler beim Löschen:', e);
    }
  },
};
