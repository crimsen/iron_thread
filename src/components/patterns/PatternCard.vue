<!--
PatternCard.vue - Card component for displaying a sewing pattern.

Shows pattern details and provides a dialog for editing.
Clicking the card opens an edit dialog with the pattern's form.
-->
<template>
  <q-card class="glass q-ma-sm border-radius-all" v-ripple @click="openPattern" style="position: relative">
    <!-- Loading-Overlay während Aktionen (Speichern/Löschen) -->
    <LoadingOverlay
      :loading="isActionLoading"
      :label="actionLoadingLabel"
      :absolute="true"
    />

    <q-card-section horizontal>
      <div class="col-auto">
        <!-- PDF thumbnail preview (first page of PDF) or fallback icon -->
        <PdfThumbnail
          v-if="pattern.filePaths && pattern.filePaths.length > 0"
          :filePath="(pattern.filePaths[0] ?? null)"
          :fileCount="pattern.filePaths.length"
          @preview="openPdfPreview"
        />
        <!-- No PDF files yet — show empty icon -->
        <div
          v-else
          class="thumpnail border-radius-left column items-center justify-center bg-grey-3"
          style="width: 100px; height: 100px"
        >
          <q-icon name="picture_as_pdf" size="40px" color="grey-5" />
        </div>
      </div>

      <div class="col">
        <div class="row full-width justify-center">
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="pattern.name || 'Unnamed'" label="Name" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="pattern.designer" label="Designer" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="pattern.price" label="Price" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-chip v-if="pattern.projects && pattern.projects.length > 0" color="primary" text-color="white">
              {{ pattern.projects.length }} Project(s)
            </q-chip>
          </div>
        </div>
      </div>
    </q-card-section>

    <!-- Quick action: preview PDF button (visible when files exist) -->
    <div
      v-if="pattern.filePaths && pattern.filePaths.length > 0"
      class="row justify-end q-pa-xs q-gutter-xs"
    >
      <q-btn
        flat
        dense
        size="sm"
        icon="visibility"
        color="primary"
        label="Preview"
        @click.stop="openPdfPreview(pattern.filePaths[0] as string)"
      />
    </div>
  </q-card>

  <!-- Edit dialog -->
  <q-dialog v-model="showDialog" v-if="modifyPattern">
    <GenericInputs
      v-model="modifyPattern"
      :schema="schema"
      :loading="isActionLoading"
      :loading-label="actionLoadingLabel"
      @save="save"
      @cancel="cancel"
      @delete="deletePattern"
      deletable
    />
  </q-dialog>

  <!-- PDF Preview dialog -->
  <PdfPreview
    v-model="showPdfPreview"
    :filePath="previewPath"
  />
</template>

<script setup lang="ts">
import type { Pattern } from 'src/types/extendedPattern';
import { ref, computed } from 'vue';
import { debug } from '@tauri-apps/plugin-log';
import GenericInputs from '../generic/GenericInputs.vue';
import LoadingOverlay from '../generic/LoadingOverlay.vue';
import PdfThumbnail from './PdfThumbnail.vue';
import PdfPreview from './PdfPreview.vue';
import { emitSave, schema, emitCancel, emitDelete } from './models';
import { savePdfToDisk } from 'src/utils';
import { usePatternStore } from 'src/stores/patternStore';

const props = defineProps<{ pattern: Pattern; readonly?: boolean }>();

const showDialog = ref(false);
const modifyPattern = ref<Pattern>();

/** State for the PDF preview dialog */
const showPdfPreview = ref(false);
const previewPath = ref<string | null>(null);

/**
 * Reactive loading state from the pattern store.
 * `isSaving` is set to `true` during save/delete operations.
 */
const patternStore = usePatternStore();
const isActionLoading = computed(() => patternStore.isSaving);
const actionLoadingLabel = computed(() =>
  patternStore.isSaving ? 'Saving pattern...' : '',
);

/** Open the full PDF preview dialog for the given file path */
const openPdfPreview = (path: string) => {
  previewPath.value = path;
  showPdfPreview.value = true;
};

/** Open the edit dialog for this pattern. */
const openPattern = () => {
  if (props.readonly) return;
  modifyPattern.value = props.pattern;
  showDialog.value = true;
};

/**
 * Save the pattern after optional file upload.
 *
 * Instead of reading the PDF as base64 (which causes OOM on large files),
 * we save it directly to disk via the Tauri FS plugin, then pass only
 * the file path string to the backend.
 *
 * @param pattern - The modified pattern data
 * @param file - Optional File object for PDF upload
 */
const save = async (pattern: Pattern, file: File | undefined = undefined) => {
  if (file) {
    // Write the file directly to disk — avoids base64 memory overhead
    pattern.filePath = await savePdfToDisk(file);
  }
  // fileData is no longer used (replaced by filePath)
  delete (pattern as Record<string, unknown>).fileData;
  await emitSave(pattern, showDialog);
};

/** Cancel editing and close the dialog. */
const cancel = () => {
  emitCancel(modifyPattern, showDialog);
};

/** Delete the pattern and close the dialog. */
const deletePattern = async (pattern: Pattern) => {
  await emitDelete(pattern, showDialog);
};
</script>
<style lang="scss" scoped></style>
