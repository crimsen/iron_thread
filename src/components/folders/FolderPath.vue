<template>
  <q-chip v-if="enabled && path" dense square class="folder-path" icon="folder">
    {{ path }}
  </q-chip>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useFolderStore } from 'src/stores/folderStore';
import type { FolderScope } from 'src/api/folder';
import { folderTrail } from './folderTrail';

const props = defineProps<{ scope: FolderScope; folderId: string | null; enabled: boolean }>();
const store = useFolderStore();
const path = computed(() =>
  folderTrail(store.folders[props.scope] ?? [], props.folderId)
    .map((folder) => folder.name)
    .join(' › '),
);
</script>

<style scoped>
.folder-path {
  color: var(--it-text-muted);
}
</style>
