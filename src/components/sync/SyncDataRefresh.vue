<template></template>

<script setup lang="ts">
import { onMounted, onUnmounted } from 'vue';
import { onDataChanged } from 'src/api/sync';
import { useFabricStore } from 'src/stores/fabricStore';
import { useFabricXProject } from 'src/stores/fabricXProject';
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';
import { usePatternStore } from 'src/stores/patternStore';
import { useProjectStore } from 'src/stores/projectStore';
import { usePersonStore } from 'src/stores/personStore';
import { useFolderStore } from 'src/stores/folderStore';
import { useKnowledgeStore } from 'src/stores/knowledgeStore';

let unlisten: (() => void) | undefined;
let debounceTimer: ReturnType<typeof setTimeout> | undefined;
let refreshing = false;
let refreshAgain = false;
let stopped = false;

onMounted(async () => {
  const stop = await onDataChanged(scheduleRefresh);
  if (stopped) stop();
  else unlisten = stop;
});

onUnmounted(() => {
  stopped = true;
  clearTimeout(debounceTimer);
  unlisten?.();
});

function scheduleRefresh() {
  clearTimeout(debounceTimer);
  debounceTimer = setTimeout(() => {
    if (refreshing) {
      refreshAgain = true;
      return;
    }
    void refreshStores();
  }, 300);
}

async function refreshStores() {
  if (refreshing) return;
  refreshing = true;
  try {
    await Promise.all([
      useFabricStore().loadFabrics(true),
      useFabricXProject().loadingFabricXProject(true),
      usePatternStore().loadPatterns(true),
      useProjectStore().loadProjects(true),
      usePersonStore().loadPersons(true),
      useKindOfFabricStore().loadKindOfFabrics(true),
      useKnowledgeStore().loadKnowledge(true),
      ...(['fabric', 'pattern', 'project', 'person', 'knowledge'] as const).map((scope) =>
        useFolderStore().loadFolders(scope, true),
      ),
    ]);
  } catch {
    // Sync refresh is best effort; store actions handle their own errors.
  } finally {
    refreshing = false;
    if (refreshAgain && !stopped) {
      refreshAgain = false;
      void refreshStores();
    }
  }
}
</script>
