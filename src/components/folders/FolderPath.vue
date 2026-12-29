<template>
  <q-chip v-if="enabled && path" dense square class="folder-path" icon="folder">
    {{ path }}
  </q-chip>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useFolderStore } from 'src/stores/folderStore';
import type { FolderScope } from 'src/api/folder';

const props = defineProps<{ scope: FolderScope; folderId: string | null; enabled: boolean }>();
const store = useFolderStore();
const path = computed(() => {
  const folders = store.folders[props.scope] ?? [];
  const names: string[] = [];
  let id = props.folderId;
  while (id) {
    const folder = folders.find((item) => item.id === id);
    if (!folder || names.length > folders.length) break;
    names.unshift(folder.name);
    id = folder.parentId;
  }
  return names.join(' › ');
});
</script>

<style scoped>
.folder-path { color: var(--it-text-muted); }
</style>
