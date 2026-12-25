import { computed, onBeforeMount, type ComputedRef } from 'vue';
import { useFabricStore } from 'src/stores/fabricStore';
import { usePatternStore } from 'src/stores/patternStore';
import type { SuggestionSource } from './genericType';

/** Max. suggestions shown at once (mobile-friendly). */
export const MAX_SUGGESTIONS = 8;

/**
 * Trim, drop empty values, deduplicate (case-insensitively, keeping the first spelling)
 * and sort alphabetically.
 */
export const distinctSorted = (values: (string | null | undefined)[]): string[] => {
  const seen = new Map<string, string>();
  for (const value of values) {
    const trimmed = (value ?? '').trim();
    if (!trimmed) continue;
    const key = trimmed.toLowerCase();
    if (!seen.has(key)) seen.set(key, trimmed);
  }
  return [...seen.values()].sort((a, b) => a.localeCompare(b));
};

/** Suggestions matching `text` (case-insensitive substring), capped at {@link MAX_SUGGESTIONS}. */
export const filterSuggestions = (options: string[], text: string): string[] => {
  const needle = text.trim().toLowerCase();
  const matches = needle
    ? options.filter((option) => option.toLowerCase().includes(needle))
    : options;
  return matches.slice(0, MAX_SUGGESTIONS);
};

/**
 * Distinct, sorted suggestions for a source, taken from already-saved records
 * (for producers, hidden fabrics are included so past values stay available).
 * Must be called from a component setup (it reads the stores and loads them on mount).
 */
export const useSuggestions = (source: SuggestionSource | undefined): ComputedRef<string[]> => {
  const fabricStore = useFabricStore();
  const patternStore = usePatternStore();

  // Make sure the source records are loaded (a no-op when they already are).
  onBeforeMount(async () => {
    if (source === 'producers') await fabricStore.loadFabrics();
    else if (source === 'designers') await patternStore.loadPatterns();
  });

  return computed(() => {
    if (source === 'producers') {
      return distinctSorted(
        [...fabricStore.fabrics, ...fabricStore.hiddenFabrics].map((f) => f.producer),
      );
    }
    if (source === 'designers') {
      return distinctSorted(patternStore.patterns.map((p) => p.designer));
    }
    return [];
  });
};
