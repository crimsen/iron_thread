<template>
  <!--
    GenericInputs.vue
    Generisches Formular zum Erstellen/Bearbeiten von Entitäten.
    Rendert Felder basierend auf einem Schema-Array und zeigt
    bei Bedarf eine Lade-Überlagerung (LoadingOverlay) an.
  -->
  <div class="generic-inputs-wrapper" style="position: relative">
    <!-- Loading-Overlay für Save-Vorgänge (Base64-Konvertierung + Backend-Aufruf) -->
    <LoadingOverlay
      :loading="loading"
      :label="computedLoadingLabel"
      :absolute="true"
    />

    <q-card class="glass border-radius-all">
      <q-toolbar v-if="title">{{ title }}</q-toolbar>
      <q-card-section class="column q-gutter-sm">
        <div v-for="field in schema" :key="field.key">
          <!-- Photo/image upload for fabrics and projects -->
          <div v-if="field.type == 'fotoPath'" class="column items-center">
            <GenericPhoto v-model="modelCopy[field.key]" @update:file="updateFile" />
          </div>
          <!-- PDF upload for patterns (GenericFile) -->
          <div v-else-if="field.type == 'filePath'" class="column items-center">
            <GenericFile v-model="modelCopy[field.key]" @update:file="updateFile" />
          </div>
          <KindOfFabricSelect
            v-else-if="field.type == 'KindOfFabricSelect'"
            v-model="modelCopy[field.key]"
          />
          <FabricSelect
            v-else-if="field.type == 'ModifyFabrics'"
            v-model="modelCopy[field.key]"
            :label="field.label"
            :type="field.type"
          />
          <div v-else-if="field.type == 'ModifyPatterns'" class="q-pa-sm">
            <PatternSelect v-model="modelCopy[field.key]" />
          </div>
          <div v-else-if="field.type == 'MultipleFotos'" class="column items-center" style="width: 100%">
            <GenericMultiPhoto
              v-model="modelCopy[field.key]"
              @update:base64="updateMultiBase64"
            />
          </div>
          <!-- Placeholder for project selection (TODO: implement ProjectSelect component) -->
          <div v-else-if="field.type == 'ModifyProjects'" class="q-pa-sm text-grey text-center">
            <q-chip v-if="modelCopy[field.key]?.length > 0" color="primary" text-color="white">
              {{ modelCopy[field.key].length }} Projekt(e) zugeordnet
            </q-chip>
            <div v-else class="text-caption">Keine Projekte zugeordnet</div>
          </div>
          <q-input
            v-else-if="field.type == 'number'"
            v-model.number="modelCopy[field.key]"
            :label="field.label"
            :type="field.type"
            :readonly="field.readonly"
          />
          <q-input
            v-else
            v-model="modelCopy[field.key]"
            :label="field.label"
            :readonly="field.readonly"
          />
        </div>
      </q-card-section>
      <q-card-actions left>
        <q-btn
          v-if="deletable"
          class="glass-btn glass-bg-negative glass-text border-radius-all"
          label="Delete"
          @click="deleteModelValue"
        >
        </q-btn>
        <q-btn
          class="glass-btn glass-bg-negative glass-text border-radius-all"
          label="Cancel"
          @click="emits('cancel')"
        />
        <q-btn
          class="glass-btn glass-bg-primary glass-text border-radius-all"
          label="Save"
          :disable="loading"
          @click="saveModelValue"
        ></q-btn>
      </q-card-actions>
    </q-card>
  </div><!-- /.generic-inputs-wrapper -->
</template>
<script setup lang="ts" generic="T extends Record<string, any>">
import { onBeforeMount, ref, watch, computed } from 'vue';
import KindOfFabricSelect from '../kindOfFabric/KindOfFabricSelect.vue';
import GenericPhoto from './GenericPhoto.vue';
import GenericFile from './GenericFile.vue';
import GenericMultiPhoto from './GenericMultiPhoto.vue';
import LoadingOverlay from './LoadingOverlay.vue';
import type { FieldConfigFabric, FieldConfigKindOfFabric, FieldConfigProject, FieldConfigPattern } from './genericType';
import { debug, info } from '@tauri-apps/plugin-log';
import FabricSelect from '../fabrics/FabricSelect.vue';
import PatternSelect from '../patterns/PatternSelect.vue';


onBeforeMount(async () => {
  await info(`mop: ${JSON.stringify(modelValue.value)}`);
  await info(`schema: ${JSON.stringify(props.schema)}`);
});

const modelValue = defineModel<T>({ required: true });
const modelCopy = ref<T>({ ...modelValue.value });

const updateFile = (value: File | undefined) => {
  file.value = value;
};

const file = ref<File>();

/**
 * Pending base64-encoded new photos for MultipleFotos (GenericMultiPhoto).
 * These are converted to base64 immediately when the user selects files.
 */
const pendingBase64Array = ref<string[]>([]);

/** Update handler for multiple photo base64 data from GenericMultiPhoto. */
const updateMultiBase64 = (base64Arr: string[]) => {
  pendingBase64Array.value = base64Arr;
};

watch(
  () => modelValue.value,
  (newVal: T) => {
    modelCopy.value = { ...newVal };
  },
  { deep: true },
);

const props = defineProps<{
  schema: FieldConfigFabric[] | FieldConfigProject[] | FieldConfigPattern[] | FieldConfigKindOfFabric[];
  title?: string;
  deletable?: boolean;
  /** Wenn true, wird eine Lade-Überlagerung (LoadingOverlay) über dem Formular eingeblendet. */
  loading?: boolean;
  /** Optionaler Label-Text für den LoadingOverlay; Standard ist "Saving..." */
  loadingLabel?: string;
}>();

/**
 * Computed label for the loading overlay.
 * Falls back to a default message when no custom label is provided.
 */
const computedLoadingLabel = computed((): string =>
  props.loadingLabel || 'Saving...',
);

const emits = defineEmits<{
  save: [data: T, photo: File | undefined];
  delete: [data: T];
  cancel: [];
}>();
const saveModelValue = () => {
  // Copy pending multi-photo base64 data into the model's fileData field
  if (pendingBase64Array.value.length > 0) {
    (modelCopy.value as Record<string, any>).fileData = [...pendingBase64Array.value];
  }
  modelValue.value = { ...modelCopy.value };
  debug(
    `hier bin ich ? ${JSON.stringify(modelValue.value)} ${JSON.stringify(modelCopy.value)}`,
  ).catch(() => {});
  emits('save', modelCopy.value, file.value);
};
const deleteModelValue = () => {
  emits('delete', modelCopy.value);
};
</script>
