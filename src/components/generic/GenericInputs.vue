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
    <!--
      Dialog-Inhaltsbereich: Vertikales Layout (column) mit Abstand zwischen den Feldern.
      Jedes Feld wird in eine volle Breite (`class="dialog-field"`) gesetzt, damit es
      nicht horizontal über den Card-Rahmen hinausragt und keine horizontale
      Scrollleiste entsteht.
    -->
    <q-card-section class="column q-gutter-sm dialog-fields">
      <div v-for="field in schema" :key="field.key" class="dialog-field">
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
          :readonly="field.readonly ?? false"
          :classes="'column'"
          :subclass="'q-gutter-sm'"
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
import { ref, watch, computed } from 'vue';
import KindOfFabricSelect from '../kindOfFabric/KindOfFabricSelect.vue';
import GenericPhoto from './GenericPhoto.vue';
import GenericFile from './GenericFile.vue';
import GenericMultiPhoto from './GenericMultiPhoto.vue';
import LoadingOverlay from './LoadingOverlay.vue';
import type { FieldConfigFabric, FieldConfigKindOfFabric, FieldConfigProject, FieldConfigPattern } from './genericType';
import { debug } from '@tauri-apps/plugin-log';
import FabricSelect from '../fabrics/FabricSelect.vue';
import PatternSelect from '../patterns/PatternSelect.vue';

// ── v-model Binding ─────────────────────────────────────────
/**
 * Das v-model von GenericInputs. Wird vom Parent über `v-model` gebunden.
 *
 * Bei Create (Hinzufügen): Der Parent übergibt ein neues, leeres Objekt
 * (z. B. `{ ...emptyFabric }`), das über den Watch unten in modelCopy
 * kopiert wird.
 *
 * Bei Edit (Bearbeiten): Der Parent übergibt eine Deep Copy des Originals
 * (z. B. `JSON.parse(JSON.stringify(project))`), damit unabhängig
 * vom Original gearbeitet wird.
 */
const modelValue = defineModel<T>({ required: true });

// ── Lokale Arbeitskopie ──────────────────────────────────────
/**
 * Lokale Arbeitskopie des Models für die v-model-Bindung im Formular.
 *
 * Wird über den Watch bei jeder Änderung von `modelValue` synchronisiert.
 * Die flache Kopie ({ ...newVal }) verhindert direkte Mutation des Originals
 * durch die Formular-Inputs.
 *
 * **Reset-Verhalten (Create):**
 * Wenn der Parent ein neues Objekt setzt (z. B. `fab.value = { ...emptyFabric }`),
 * ändert sich die Referenz von `modelValue.value`. Der Watch feuert und
 * überschreibt `modelCopy` mit den leeren Werten. Dadurch werden alte Daten
 * aus vorherigen Edit-Durchläufen zuverlässig entfernt.
 *
 * **Edit-Verhalten:**
 * Der Parent übergibt eine Deep Copy des zu bearbeitenden Datensatzes.
 * Da auch hier eine neue Objekt-Referenz gesetzt wird, feuert der Watch
 * und kopiert die vorhandenen Daten nach modelCopy.
 */
const modelCopy = ref<T>({} as T);

/**
 * Synchronisiert modelCopy immer dann, wenn modelValue sich ändert.
 *
 * - `immediate: true` → Initialisiert modelCopy beim ersten Mounten
 * - `deep: true` → Erkennt auch tiefe Mutationen im modelValue-Objekt
 *
 * Wichtig: Bei Create übergibt der Parent ein NEUES leeres Objekt als Referenz.
 * Dadurch ändert sich der Rückgabewert von `() => modelValue.value`, und der
 * Watch feuert zuverlässig – selbst wenn die Komponente gemountet bleibt
 * (wie bei Quasar's `<q-dialog>` ohne `v-if`).
 */
watch(
  () => modelValue.value,
  (newVal: T) => {
    modelCopy.value = { ...newVal };
  },
  { deep: true, immediate: true },
);

// ── Datei-Handling ──────────────────────────────────────────
const file = ref<File>();

const updateFile = (value: File | undefined) => {
  file.value = value;
};

/**
 * Ausstehende Base64-kodierte Fotos für MultipleFotos (GenericMultiPhoto).
 * Werden sofort beim Datei-Auswählen konvertiert.
 */
const pendingBase64Array = ref<string[]>([]);

/** Update-Handler für Base64-Daten von GenericMultiPhoto. */
const updateMultiBase64 = (base64Arr: string[]) => {
  pendingBase64Array.value = base64Arr;
};

const props = defineProps<{
  schema: FieldConfigFabric[] | FieldConfigProject[] | FieldConfigPattern[] | FieldConfigKindOfFabric[];
  title?: string;
  deletable?: boolean;
  /** Whether a loading overlay should be shown (e.g. during save/delete operations) */
  loading?: boolean;
  /** Optional label text for the loading overlay */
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

<style lang="scss" scoped>
/**
 * GenericInputs.vue – Dialog-Formular-Layout.
 *
 * `.dialog-fields`: Container für die vertikale Anordnung der Formularfelder.
 *   - `width: 100%` → Stellt sicher, dass der Container die volle Breite der Card einnimmt
 *
 * `.dialog-field`: Jedes einzelne Formularfeld.
 *   - `width: 100%` → Verhindert horizontales Überlaufen durch breite Inhalte (Selects, Photo-Uploads)
 *   - Zusammen mit `overflow-x: hidden` auf dem Container (definiert in app.scss) wird
 *     sichergestellt, dass der Dialog nur vertikal scrollt – niemals horizontal.
 */
.dialog-fields {
  width: 100%;
}

.dialog-field {
  width: 100%;
}
</style>