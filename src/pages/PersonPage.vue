<template>
  <q-page class="column page-content"
    ><div class="row no-wrap q-col-gutter-md">
      <div class="col">
        <PersonsList :selected-id="selectedId" :split-view="splitView" @activate="activate" />
      </div>
      <div v-if="splitView" class="col-auto">
        <div class="detail-panel">
          <GenericInputs
            v-if="selected"
            :model-value="selected"
            :schema="schema"
            readonly
            @edit="editSelected"
            @cancel="selectedId = null"
          />
        </div>
      </div>
    </div>
    <LoadingOverlay
      :loading="busy"
      :label="store.isDeleting ? t('common.deleting') : t('common.saving')"
    />
    <q-dialog v-model="addOpen" class="entity-form-dialog"
      ><GenericInputs
        v-model="form"
        :schema="schema"
        :title="t('persons.new')"
        @save="save"
        @cancel="addOpen = false"
    /></q-dialog>
    <q-dialog v-model="dialogOpen" v-if="dialogModel" class="entity-form-dialog"
      ><GenericInputs
        v-model="dialogModel"
        :schema="schema"
        :readonly="mode === 'view'"
        :title="dialogModel.name || t('persons.unnamed')"
        deletable
        @save="saveDialog"
        @cancel="dialogOpen = false"
        @edit="mode = 'edit'"
        @delete="confirmDelete"
    /></q-dialog>
    <q-dialog v-model="deleteOpen"
      ><q-card class="glass border-radius-all"
        ><q-card-section
          ><div class="text-h6">{{ t('persons.deleteConfirmTitle') }}</div>
          <div class="q-mt-sm">{{ t('persons.deleteConfirmBody') }}</div>
          <div class="text-caption text-muted q-mt-sm">
            {{ t('persons.deleteConfirmNote') }}
          </div></q-card-section
        ><q-card-actions align="right"
          ><q-btn
            class="glass-btn glass-text border-radius-all"
            :label="t('common.cancel')"
            v-close-popup /><q-btn
            class="glass-btn glass-bg-negative glass-text border-radius-all"
            :label="t('common.delete')"
            :disable="busy"
            @click="remove" /></q-card-actions></q-card
    ></q-dialog>
    <q-page-sticky position="bottom-right" :offset="[18, 18]"
      ><q-btn
        class="glass-bg-primary fab-glass"
        fab
        icon="add"
        :aria-label="t('persons.new')"
        @click="openAdd"
        ><q-tooltip>{{ t('shortcuts.new') }}</q-tooltip></q-btn
      ></q-page-sticky
    ></q-page
  >
</template>
<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useQuasar } from 'quasar';
import PersonsList from 'src/components/persons/PersonsList.vue';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import { emitDelete, emitSave, emptyPerson, schema } from 'src/components/persons/models';
import { usePersonStore } from 'src/stores/personStore';
import { useGlobalShortcuts } from 'src/utils/shortcuts';
import type { Person } from 'src/types/extendedPerson';
const { t } = useI18n();
const $q = useQuasar();
const store = usePersonStore();
const selectedId = ref<string | null>(null);
const selected = computed(() => store.persons.find((p) => p.id === selectedId.value));
const splitView = computed(() => !$q.screen.lt.md && !!selected.value);
watch(selected, (p) => {
  if (selectedId.value && !p) selectedId.value = null;
});
const addOpen = ref(false);
const dialogOpen = ref(false);
const deleteOpen = ref(false);
const mode = ref<'view' | 'edit'>('view');
const dialogModel = ref<Person>();
const form = ref<Person>({ ...emptyPerson });
const busy = computed(() => store.isSaving || store.isDeleting);
function view(id: string) {
  const p = store.persons.find((x) => x.id === id);
  if (!p) return;
  dialogModel.value = JSON.parse(JSON.stringify(p));
  mode.value = 'view';
  dialogOpen.value = true;
}
function activate(id: string) {
  if ($q.screen.lt.md) view(id);
  else selectedId.value = id;
}
function editSelected() {
  if (!selected.value) return;
  dialogModel.value = JSON.parse(JSON.stringify(selected.value));
  mode.value = 'edit';
  dialogOpen.value = true;
}
function openAdd() {
  form.value = { ...emptyPerson, measurements: {} };
  addOpen.value = true;
}
async function save(p: Person) {
  await emitSave(p, addOpen);
}
async function saveDialog(p: Person) {
  await emitSave(p, dialogOpen);
}
function confirmDelete() {
  deleteOpen.value = true;
}
async function remove() {
  if (!dialogModel.value) return;
  try {
    await emitDelete(dialogModel.value, dialogOpen);
  } finally {
    deleteOpen.value = false;
  }
}
useGlobalShortcuts({
  onNew: openAdd,
  onEscape: () => (selectedId.value = null),
  isDialogOpen: () => addOpen.value || dialogOpen.value || deleteOpen.value,
});
</script>
