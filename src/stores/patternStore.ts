// Pattern Pinia store - manages pattern state and CRUD operations.

import { acceptHMRUpdate, defineStore } from 'pinia';
import { patternApi } from 'src/api/pattern';
import type { Pattern } from 'src/types/extendedPattern';
import { debug, error } from '@tauri-apps/plugin-log';

export const usePatternStore = defineStore('patternStore', {
  state: () => ({
    /** Array of all patterns loaded from the backend */
    patterns: [] as Pattern[],
    /** Whether a data-loading operation (initial fetch) is in progress */
    isLoading: false,
    /** Whether a save operation is in progress (separate from isLoading) */
    isSaving: false,
    /** Whether a delete operation is in progress */
    isDeleting: false,
    /** Whether patterns were loaded at least once (avoids redundant reloads). */
    loaded: false,
    /** Error message from the last failed operation, or null */
    hasError: null as string | null,
  }),
  actions: {
    /**
     * Load all patterns from the backend.
     * Updates the `patterns` array and handles loading/error states.
     * Without `force` it only loads once.
     */
    async loadPatterns(force = false) {
      if (this.loaded && !force) return;
      this.isLoading = true;
      await debug('loading Patterns');
      try {
        await debug('waiting for Patterns');
        this.patterns = await patternApi.getAll();
        this.loaded = true;
      } catch (err) {
        this.hasError = err as string;
        await error(this.hasError);
      } finally {
        await debug('finish loading Patterns');
        this.isLoading = false;
      }
    },

    /**
     * Save (create or update) a pattern.
     * Adds the saved pattern to the store or updates it in-place.
     * Uses the `isSaving` flag (separate from `isLoading`) so that
     * the initial-load spinner and the save-overlay can be shown independently.
     * @param pattern - The pattern data to save
     */
    async savePattern(pattern: Pattern) {
      this.isSaving = true;
      await debug(`save Pattern ${JSON.stringify(pattern)}`);
      try {
        await debug('wait to save Pattern');
        const newPattern = await patternApi.save(pattern);
        const idx = this.patterns.findIndex((p) => p.id === newPattern.id);
        if (idx < 0) {
          this.patterns.push(newPattern);
        } else {
          this.patterns[idx] = { ...newPattern };
        }
      } catch (err) {
        this.hasError = err as string;
        await error(this.hasError);
      } finally {
        await debug('finish save Pattern');
        this.isSaving = false;
      }
    },

    /**
     * Delete a pattern by its ID and remove it from the store.
     * @param pattern - The pattern to delete
     */
    async deletePattern(pattern: Pattern) {
      this.isDeleting = true;
      try {
        const retVal = await patternApi.deletePattern(pattern);
        await debug(`delete ${JSON.stringify(retVal)}`);
        const idx = this.patterns.findIndex((p) => p.id === retVal);
        if (idx >= 0) {
          this.patterns.splice(idx, 1);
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
  import.meta.hot.accept(acceptHMRUpdate(usePatternStore, import.meta.hot));
}
