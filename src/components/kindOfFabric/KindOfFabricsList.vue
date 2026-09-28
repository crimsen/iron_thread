<!--
KindOfFabricsList.vue - List component for KindOfFabric entries.

Displays all kind-of-fabric entries in a Quasar list.
Each item is clickable to open an edit/delete dialog.
Also provides a delete button directly on each list item.
-->

<template>
  <!-- Loading indicator -->
  <div v-if="kindOfFabricStore.isLoading" class="text-center q-pa-md">
    <q-spinner color="primary" size="3em" />
    <p>Loading kind of fabrics...</p>
  </div>

  <!-- Error message -->
  <div v-else-if="kindOfFabricStore.hasError" class="text-center q-pa-md text-negative">
    <q-icon name="error" size="2em" />
    <p>{{ kindOfFabricStore.hasError }}</p>
  </div>

  <!-- Empty state -->
  <div v-else-if="!kindOfFabricStore.kindOfFabrics || kindOfFabricStore.kindOfFabrics.length === 0" class="text-center q-pa-md text-grey">
    <q-icon name="inventory_2" size="3em" />
    <p>No kind of fabrics defined yet.</p>
    <p class="text-caption">Use the + button to add one.</p>
  </div>

  <!-- List of kind-of-fabric entries -->
  <q-list v-else bordered separator class="q-ma-md rounded-borders">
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
        <q-item-label>{{ kind.name }}</q-item-label>
        <q-item-label caption>ID: {{ kind.id }}</q-item-label>
      </q-item-section>

      <q-item-section side>
        <q-btn
          flat
          round
          dense
          color="negative"
          icon="delete"
          @click.stop="confirmDelete(kind)"
        >
          <q-tooltip>Delete this kind of fabric</q-tooltip>
        </q-btn>
      </q-item-section>
    </q-item>
  </q-list>

  <!-- Edit/Create dialog using GenericInputs -->
  <q-dialog v-model="showDialog" @before-show="onBeforeShow" @before-hide="onBeforeHide">
    <GenericInputs
      v-model="currentKindOfFabric"
      :schema="schema"
      :title="isEditing ? 'Edit Kind of Fabric' : 'New Kind of Fabric'"
      :deletable="isEditing"
      @save="save"
      @cancel="cancel"
      @delete="deleteKindOfFabric"
    />
  </q-dialog>

  <!-- Delete confirmation dialog -->
  <q-dialog v-model="showDeleteConfirm">
    <q-card class="glass border-radius-all">
      <q-card-section class="row items-center q-gutter-sm">
        <q-icon name="warning" color="negative" size="2em" />
        <span class="q-ml-sm">Delete "{{ deleteTarget?.name }}"?</span>
      </q-card-section>
      <q-card-actions align="right">
        <q-btn flat label="Cancel" color="primary" v-close-popup />
        <q-btn flat label="Delete" color="negative" @click="executeDelete" v-close-popup />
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
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import { schema, emptyKindOfFabric, emitSave, emitCancel, emitDelete } from './models';
import type { KindOfFabric } from 'src/types/kindOfFabric';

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

/**
 * Load all KindOfFabric entries from the backend on mount.
 */
onBeforeMount(async () => {
  await kindOfFabricStore.loadKindOfFabrics();
});

/**
 * Open the edit dialog for an existing KindOfFabric entry.
 *
 * @param kind - The KindOfFabric entry to edit
 */
const openEditDialog = (kind: KindOfFabric) => {
  currentKindOfFabric.value = { ...kind };
  isEditing.value = true;
  showDialog.value = true;
};

/**
 * Reset the form when the dialog is about to open.
 * If not editing, ensure we start with an empty entry.
 */
const onBeforeShow = () => {
  if (!isEditing.value) {
    currentKindOfFabric.value = { ...emptyKindOfFabric };
  }
};

/**
 * Reset editing state when the dialog is hidden.
 */
const onBeforeHide = () => {
  isEditing.value = false;
};

/**
 * Open the delete confirmation dialog for a KindOfFabric entry.
 *
 * @param kind - The entry to delete
 */
const confirmDelete = (kind: KindOfFabric) => {
  deleteTarget.value = kind;
  showDeleteConfirm.value = true;
};

/**
 * Execute the deletion after user confirmation.
 * Calls the store's delete method and emits the delete event.
 */
const executeDelete = async () => {
  if (deleteTarget.value) {
    await emitDelete(deleteTarget.value, undefined);
    deleteTarget.value = null;
  }
};

/**
 * Save the current KindOfFabric entry (create or update).
 *
 * @param kindOfFabric - The data to persist
 */
const save = async (kindOfFabric: KindOfFabric) => {
  await emitSave(kindOfFabric, showDialog);
};

/**
 * Cancel the edit/create dialog without saving.
 */
const cancel = () => {
  emitCancel(showDialog);
};

/**
 * Delete a KindOfFabric entry via the edit dialog's delete button.
 *
 * @param kindOfFabric - The entry to delete
 */
const deleteKindOfFabric = async (kindOfFabric: KindOfFabric) => {
  await emitDelete(kindOfFabric, showDialog);
};
</script>