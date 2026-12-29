<template>
  <q-btn
    v-if="enabled"
    flat
    round
    dense
    icon="drive_file_move"
    :aria-label="t('folders.moveEntryNamed', { name })"
    @click.stop
  >
    <q-menu anchor="bottom right" self="top right">
      <q-list dense style="min-width: 180px">
        <q-item clickable v-close-popup @click="move(null)">
          <q-item-section>{{ t('folders.noFolder') }}</q-item-section>
        </q-item>
        <q-item
          v-for="folder in folders"
          :key="folder.id"
          clickable
          v-close-popup
          @click="move(folder.id)"
        >
          <q-item-section>{{ folder.name }}</q-item-section>
        </q-item>
      </q-list>
    </q-menu>
  </q-btn>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useFolderStore } from 'src/stores/folderStore';
import { useFabricStore } from 'src/stores/fabricStore';
import { usePatternStore } from 'src/stores/patternStore';
import { useProjectStore } from 'src/stores/projectStore';
import { usePersonStore } from 'src/stores/personStore';
import { useKnowledgeStore } from 'src/stores/knowledgeStore';
import type { FolderScope } from 'src/api/folder';

const props = defineProps<{ scope: FolderScope; id: string; name: string; enabled: boolean }>();
const { t } = useI18n();
const foldersStore = useFolderStore();
const folders = computed(() => {
  return foldersStore.folders[props.scope] ?? [];
});

async function move(folderId: string | null) {
  await foldersStore.moveEntry(props.scope, props.id, folderId);
  if (props.scope === 'fabric') await useFabricStore().loadFabrics(true);
  else if (props.scope === 'pattern') await usePatternStore().loadPatterns(true);
  else if (props.scope === 'project') await useProjectStore().loadProjects(true);
  else if (props.scope === 'knowledge') await useKnowledgeStore().loadKnowledge(true);
  else await usePersonStore().loadPersons(true);
}
</script>
