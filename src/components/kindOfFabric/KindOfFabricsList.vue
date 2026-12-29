<!--
KindOfFabricsList.vue - List component for KindOfFabric entries.

Displays all fabric types in a Quasar list. Each item opens an edit/delete
dialog; a delete button is available directly on each row.
-->

<template>
  <!-- Loading indicator (only on the very first load) -->
  <div
    v-if="kindOfFabricStore.isLoading && kindOfFabricStore.kindOfFabrics.length === 0"
    class="column items-center q-pa-xl"
  >
    <q-spinner color="primary" size="3em" />
    <p class="text-muted q-mt-sm">{{ t('kindOfFabrics.loading') }}</p>
  </div>

  <!-- Error message -->
  <div v-else-if="kindOfFabricStore.hasError" class="empty-state text-center q-pa-xl text-negative">
    <q-icon name="error" size="2.5em" />
    <p class="q-mt-sm">{{ t('errors.loadFailed') }}</p>
  </div>

  <!-- Empty state -->
  <div
    v-else-if="!kindOfFabricStore.kindOfFabrics || kindOfFabricStore.kindOfFabrics.length === 0"
    class="empty-state text-center q-pa-xl"
  >
    <q-icon name="category" size="3.5rem" color="grey-5" />
    <div class="empty-title q-mt-md">{{ t('kindOfFabrics.empty') }}</div>
    <div class="text-muted q-mt-xs">{{ t('kindOfFabrics.emptyHint') }}</div>
  </div>

  <!-- List of fabric types -->
  <q-list v-else class="glass border-radius-all q-ma-md">
    <q-item
      v-for="(kind, index) in kindOfFabricStore.kindOfFabrics"
      :key="`kindOfFabric-${index}`"
      clickable
      v-ripple
      @click="openEditDialog(kind)"
    >
      <q-item-section avatar>
        <q-icon name="category" color="primary" />
      </q-item-section>

      <q-item-section>
        <q-item-label class="text-weight-medium">{{ kindOfFabricName(kind, t) }}</q-item-label>
      </q-item-section>

      <q-item-section side>
        <q-btn
          flat
          round
          dense
          color="negative"
          icon="delete"
          :aria-label="t('common.delete')"
          @click.stop="confirmDelete(kind)"
        >
          <q-tooltip>{{ t('common.delete') }}</q-tooltip>
        </q-btn>
      </q-item-section>
    </q-item>
  </q-list>

  <!-- Edit/Create dialog -->
  <q-dialog v-model="showDialog" @before-show="onBeforeShow" @before-hide="onBeforeHide">
    <GenericInputs
      v-model="currentKindOfFabric"
      :schema="schema"
      :title="t('kindOfFabrics.new')"
      :deletable="isEditing"
      :loading="kindOfFabricStore.isLoading"
      :loading-label="t('common.saving')"
      @save="save"
      @cancel="cancel"
      @delete="deleteKindOfFabric"
    />
  </q-dialog>

  <!-- Spinner while a fabric type is being deleted (row action). -->
  <LoadingOverlay :loading="kindOfFabricStore.isDeleting" :label="t('common.deleting')" />

  <!-- Delete confirmation dialog -->
  <q-dialog v-model="showDeleteConfirm">
    <q-card class="glass border-radius-all">
      <q-card-section class="row items-center q-gutter-sm">
        <q-icon name="warning" color="negative" size="2em" />
        <span class="q-ml-sm">{{
          t('kindOfFabrics.deleteConfirm', {
            name: deleteTarget ? kindOfFabricName(deleteTarget, t) : '',
          })
        }}</span>
      </q-card-section>
      <q-card-actions align="right">
        <q-btn
          class="glass-btn glass-text border-radius-all"
          :label="t('common.cancel')"
          v-close-popup
        />
        <q-btn
          class="glass-btn glass-bg-negative glass-text border-radius-all"
          :label="t('common.delete')"
          @click="executeDelete"
          v-close-popup
        />
      </q-card-actions>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
/**
 * @file KindOfFabricsList.vue
 * Provides a full CRUD UI for KindOfFabric entries.
 * Loads data on mount and offers create, edit and delete functionality.
 */

import { onBeforeMount, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import {
  schema,
  emptyKindOfFabric,
  emitSave,
  emitCancel,
  emitDelete,
  kindOfFabricName,
} from './models';
import type { KindOfFabric } from 'src/types/kindOfFabric';

const { t } = useI18n();

/** The Pinia store for kind-of-fabric data. */
const kindOfFabricStore = useKindOfFabricStore();

/** Whether the edit/create dialog is visible. */
const showDialog = ref(false);

/** Whether the delete confirmation dialog is visible. */
const showDeleteConfirm = ref(false);

/** The KindOfFabric entry currently being edited or created. */
const currentKindOfFabric = ref<KindOfFabric>({ ...emptyKindOfFabric });

/** Whether we are editing an existing entry (true) or creating a new one (false). */
const isEditing = ref(false);

/** The entry that the user wants to delete, before confirmation. */
const deleteTarget = ref<KindOfFabric | null>(null);

/** Name of the entry as opened for editing — used to detect a preset rename. */
const originalName = ref<string | null>(null);

onBeforeMount(async () => {
  await kindOfFabricStore.loadKindOfFabrics();
});

const openEditDialog = (kind: KindOfFabric) => {
  currentKindOfFabric.value = { ...kind };
  originalName.value = kind.name;
  isEditing.value = true;
  showDialog.value = true;
};

/**
 * Open the dialog for a new entry. Exposed so the page's FAB can reach it,
 * since the dialog lives in this component.
 */
const openAddDialog = () => {
  isEditing.value = false;
  showDialog.value = true;
};

defineExpose({ openAddDialog });

const onBeforeShow = () => {
  if (!isEditing.value) {
    currentKindOfFabric.value = { ...emptyKindOfFabric };
  }
};

const onBeforeHide = () => {
  isEditing.value = false;
};

const confirmDelete = (kind: KindOfFabric) => {
  deleteTarget.value = kind;
  showDeleteConfirm.value = true;
};

const executeDelete = async () => {
  if (deleteTarget.value) {
    await emitDelete(deleteTarget.value, undefined);
    deleteTarget.value = null;
  }
};

const save = async (kindOfFabric: KindOfFabric) => {
  // Renaming a preset turns it into a user-created fabric type (no i18n key).
  if (kindOfFabric.presetKey && kindOfFabric.name !== originalName.value) {
    kindOfFabric.presetKey = null;
  }
  await emitSave(kindOfFabric, showDialog);
};

const cancel = () => {
  emitCancel(showDialog);
};

const deleteKindOfFabric = async (kindOfFabric: KindOfFabric) => {
  await emitDelete(kindOfFabric, showDialog);
};
</script>

<style scoped>
.empty-title {
  font-size: 1.05rem;
  font-weight: 600;
  color: var(--it-text);
}
</style>
