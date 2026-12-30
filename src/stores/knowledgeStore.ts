import { defineStore } from 'pinia';
import { ref } from 'vue';
import { knowledgeApi } from 'src/api/knowledge';
import type { Knowledge, KnowledgeWrite, NewKnowledgeFile } from 'src/types/extendedKnowledge';

export const useKnowledgeStore = defineStore('knowledgeStore', () => {
  const entries = ref<Knowledge[]>([]);
  const isLoading = ref(false);
  const loaded = ref(false);
  const loadFailed = ref(false);
  let mutationVersion = 0;
  let reloadRequested = false;
  let loading: Promise<void> | undefined;

  function loadKnowledge(force = false): Promise<void> {
    if (loading) {
      if (force) reloadRequested = true;
      return loading;
    }
    if (loaded.value && !loadFailed.value && !force) return Promise.resolve();
    loading = refresh().finally(() => {
      loading = undefined;
    });
    return loading;
  }

  async function refresh() {
    isLoading.value = true;
    loadFailed.value = false;
    try {
      let version: number;
      let result: Knowledge[];
      do {
        version = mutationVersion;
        reloadRequested = false;
        result = await knowledgeApi.getKnowledge();
      } while (version !== mutationVersion || reloadRequested);
      entries.value = result;
      loaded.value = true;
    } catch {
      loadFailed.value = true;
    } finally {
      isLoading.value = false;
    }
  }

  function applySavedEntry(saved: Knowledge) {
    mutationVersion++;
    const index = entries.value.findIndex((entry) => entry.id === saved.id);
    if (index === -1) entries.value.push(saved);
    else entries.value[index] = saved;
    return saved;
  }

  async function saveKnowledge(data: KnowledgeWrite) {
    return applySavedEntry(await knowledgeApi.saveKnowledge(data));
  }

  async function attachKnowledgeFiles(id: string, newFiles: NewKnowledgeFile[]) {
    return applySavedEntry(await knowledgeApi.attachKnowledgeFiles(id, newFiles));
  }

  async function deleteKnowledge(id: string) {
    await knowledgeApi.deleteKnowledge(id);
    mutationVersion++;
    entries.value = entries.value.filter((entry) => entry.id !== id);
  }

  return {
    entries,
    isLoading,
    loaded,
    loadFailed,
    loadKnowledge,
    saveKnowledge,
    attachKnowledgeFiles,
    deleteKnowledge,
  };
});
