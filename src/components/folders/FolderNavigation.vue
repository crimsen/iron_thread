<template>
  <div v-if="enabled" class="folder-navigation">
    <div class="folder-breadcrumb row items-center q-px-sm q-py-xs">
      <nav class="row items-center col folder-crumbs" :aria-label="t('folders.navigation')">
        <template v-for="(folder, index) in path" :key="folder?.id ?? 'root'">
          <q-btn
            flat
            dense
            no-caps
            :label="folder?.name ?? t('folders.root')"
            :aria-current="index === path.length - 1 ? 'page' : undefined"
            @click="currentFolderId = folder?.id ?? null"
          />
          <q-btn
            v-if="folder"
            flat
            round
            dense
            size="sm"
            icon="more_vert"
            :aria-label="t('folders.actions', { name: folder.name })"
          >
            <q-menu>
              <q-list dense>
                <q-item clickable v-close-popup @click="rename(folder)"
                  ><q-item-section>{{ t('folders.rename') }}</q-item-section></q-item
                >
                <q-item clickable v-close-popup @click="remove(folder)"
                  ><q-item-section>{{ t('folders.delete') }}</q-item-section></q-item
                >
              </q-list>
            </q-menu>
          </q-btn>
          <span v-if="index < path.length - 1" class="text-muted" aria-hidden="true">›</span>
        </template>
      </nav>
      <q-btn
        flat
        round
        dense
        icon="create_new_folder"
        :aria-label="t('folders.create')"
        @click="create"
      />
    </div>
    <div v-if="$q.screen.gt.sm" class="folder-tree glass border-radius-all q-pa-sm">
      <q-list dense>
        <q-item
          clickable
          :active="currentFolderId === null"
          active-class="folder-active"
          @click="currentFolderId = null"
        >
          <q-item-section avatar><q-icon name="folder_open" size="18px" /></q-item-section>
          <q-item-section>{{ t('folders.root') }}</q-item-section>
        </q-item>
        <q-item
          v-for="folder in treeFolders"
          :key="folder.id"
          clickable
          :active="folder.id === currentFolderId"
          active-class="folder-active"
          :style="{ paddingInlineStart: `${12 + folder.depth * 16}px` }"
          @click="currentFolderId = folder.id"
        >
          <q-item-section avatar><q-icon name="folder" size="18px" /></q-item-section>
          <q-item-section>{{ folder.name }}</q-item-section>
          <q-item-section side>
            <q-btn
              flat
              round
              dense
              size="sm"
              icon="more_vert"
              :aria-label="t('folders.actions', { name: folder.name })"
              @click.stop
            >
              <q-menu>
                <q-list dense>
                  <q-item clickable v-close-popup @click="rename(folder)"
                    ><q-item-section>{{ t('folders.rename') }}</q-item-section></q-item
                  >
                  <q-item clickable v-close-popup @click="remove(folder)"
                    ><q-item-section>{{ t('folders.delete') }}</q-item-section></q-item
                  >
                </q-list>
              </q-menu>
            </q-btn>
          </q-item-section>
        </q-item>
      </q-list>
    </div>
    <q-list v-if="$q.screen.lt.md" dense class="mobile-subfolders q-px-sm q-pb-sm">
      <q-item
        v-for="folder in children"
        :key="folder.id"
        clickable
        @click="currentFolderId = folder.id"
      >
        <q-item-section avatar><q-icon name="folder" size="18px" /></q-item-section>
        <q-item-section>{{ folder.name }}</q-item-section>
        <q-item-section side>
          <q-btn
            flat
            round
            dense
            size="sm"
            icon="more_vert"
            :aria-label="t('folders.actions', { name: folder.name })"
            @click.stop
          >
            <q-menu>
              <q-list dense>
                <q-item clickable v-close-popup @click="rename(folder)"
                  ><q-item-section>{{ t('folders.rename') }}</q-item-section></q-item
                >
                <q-item clickable v-close-popup @click="remove(folder)"
                  ><q-item-section>{{ t('folders.delete') }}</q-item-section></q-item
                >
              </q-list>
            </q-menu>
          </q-btn>
        </q-item-section>
      </q-item>
    </q-list>
    <q-dialog v-model="dialogOpen" :persistent="dialogMode === 'delete'" class="entity-form-dialog">
      <q-card class="glass border-radius-all">
        <q-card-section class="q-pa-md">
          <div class="text-h6">{{ dialogTitle }}</div>
          <div v-if="dialogMode === 'delete'" class="q-mt-sm">
            {{ t('folders.deleteConfirm', { name: dialogFolder?.name }) }}
          </div>
          <q-input
            v-else
            v-model="dialogName"
            autofocus
            dense
            outlined
            class="q-mt-md"
            :label="t('folders.name')"
            :error="dialogNameInvalid"
            :error-message="t('folders.nameRequired')"
            @keyup.enter="submitDialog"
          />
        </q-card-section>
        <q-card-actions align="right" class="q-pa-md q-gutter-sm">
          <q-btn
            class="glass-btn glass-text border-radius-all"
            :label="t('common.cancel')"
            :disable="deleting"
            @click="dialogOpen = false"
          />
          <q-btn
            v-if="dialogMode === 'delete'"
            class="glass-btn glass-bg-negative glass-text border-radius-all"
            :label="t('common.delete')"
            :loading="deleting"
            @click="submitDialog"
          />
          <q-btn
            v-else
            class="glass-btn glass-bg-primary glass-text border-radius-all"
            :label="t('common.save')"
            @click="submitDialog"
          />
        </q-card-actions>
      </q-card>
    </q-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeMount, ref, watch } from 'vue';
import { Notify } from 'quasar';
import { useI18n } from 'vue-i18n';
import { useFolderStore } from 'src/stores/folderStore';
import type { Folder } from 'src/types/folder';
import type { FolderScope } from 'src/api/folder';
import { folderTrail } from './folderTrail';

const props = defineProps<{ scope: FolderScope; enabled: boolean }>();
const currentFolderId = defineModel<string | null>({ default: null });
const { t } = useI18n();
const store = useFolderStore();
const dialogOpen = ref(false);
const dialogMode = ref<'create' | 'rename' | 'delete'>('create');
const dialogFolder = ref<Folder | null>(null);
const dialogName = ref('');
const dialogNameInvalid = ref(false);
const deleting = ref(false);
const dialogTitle = computed(() => t(`folders.${dialogMode.value}`));
const folders = computed(() => store.folders[props.scope] ?? []);
const path = computed(() => [null, ...folderTrail(folders.value, currentFolderId.value)]);
watch(
  () => store.folderSnapshots[props.scope],
  (current, previous) => {
    const selected = currentFolderId.value;
    if (!props.enabled || !current || !selected || current.some((folder) => folder.id === selected))
      return;
    const priorPath = folderTrail(previous ?? [], selected);
    currentFolderId.value =
      priorPath.reverse().find((parent) => current.some((folder) => folder.id === parent.id))?.id ??
      null;
  },
  { immediate: true },
);
const children = computed(() =>
  folders.value.filter((folder) => folder.parentId === currentFolderId.value),
);
const treeFolders = computed(() => {
  const result: Array<Folder & { depth: number }> = [];
  const append = (parentId: string | null, depth: number) => {
    for (const folder of folders.value.filter((item) => item.parentId === parentId)) {
      result.push({ ...folder, depth });
      append(folder.id, depth + 1);
    }
  };
  append(null, 0);
  return result;
});

function create() {
  openDialog('create');
}
function rename(folder: Folder) {
  openDialog('rename', folder);
}
function remove(folder: Folder) {
  openDialog('delete', folder);
}
function openDialog(mode: typeof dialogMode.value, folder?: Folder) {
  dialogMode.value = mode;
  dialogFolder.value = folder ?? null;
  dialogName.value = folder?.name ?? '';
  dialogNameInvalid.value = false;
  dialogOpen.value = true;
}
async function submitDialog() {
  if (dialogMode.value === 'delete') {
    if (!dialogFolder.value || deleting.value) return;
    deleting.value = true;
    try {
      const refreshed = await store.deleteFolder(props.scope, dialogFolder.value.id);
      dialogOpen.value = false;
      if (!refreshed) Notify.create({ type: 'warning', message: t('folders.refreshFailed') });
    } catch (error) {
      console.warn('FolderNavigation: could not delete folder', error);
      Notify.create({ type: 'negative', message: t('folders.deleteFailed') });
    } finally {
      deleting.value = false;
    }
    return;
  }
  const name = dialogName.value.trim();
  if (!name) {
    dialogNameInvalid.value = true;
    return;
  }
  if (dialogMode.value === 'create') {
    await store.createFolder(props.scope, name, currentFolderId.value);
  } else if (dialogFolder.value) {
    await store.renameFolder(props.scope, dialogFolder.value.id, name, dialogFolder.value.parentId);
  }
  dialogOpen.value = false;
}
watch(dialogName, (name) => {
  if (name.trim()) dialogNameInvalid.value = false;
});
onBeforeMount(() => {
  if (props.enabled)
    void store.loadFolders(props.scope).catch(() => {
      Notify.create({ type: 'warning', message: t('folders.refreshFailed') });
    });
});
</script>

<style scoped>
.folder-active {
  color: var(--it-nav-active-text);
  background: var(--it-surface-strong);
}
.folder-crumbs {
  min-width: 0;
  overflow-x: auto;
}
.folder-navigation {
  min-width: 0;
}
.folder-breadcrumb {
  min-width: 0;
}
</style>
