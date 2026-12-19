<!--
PatternCard.vue - Card component for displaying a sewing pattern.

Shows pattern details and provides a dialog for editing.
Clicking the card opens an edit dialog with the pattern's form.
-->
<template>
  <q-card
    class="glass q-ma-sm border-radius-all card-fill"
    v-ripple
    @click="openPattern"
    style="position: relative"
  >
    <LoadingOverlay :loading="isActionLoading" :label="t('common.saving')" :absolute="true" />

    <q-card-section horizontal>
      <div class="col-auto">
        <!-- PDF thumbnail preview or fallback icon -->
        <PdfThumbnail
          v-if="pattern.filePaths && pattern.filePaths.length > 0"
          :filePath="pattern.filePaths[0] ?? null"
          :fileCount="pattern.filePaths.length"
          @preview="openPdfPreview"
        />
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
            <q-input readonly :modelValue="pattern.name || '—'" :label="t('fields.name')" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="pattern.designer" :label="t('fields.designer')" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input
              readonly
              :modelValue="formatCurrency(pattern.price, settings.currency, settings.locale)"
              :label="t('fields.price')"
            />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-chip
              v-if="pattern.projects && pattern.projects.length > 0"
              color="primary"
              text-color="white"
            >
              {{ t('fabrics.projects', { count: pattern.projects.length }) }}
            </q-chip>
          </div>
        </div>
      </div>
    </q-card-section>

    <!-- Quick action: preview PDF -->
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
        :label="t('fabrics.preview')"
        @click.stop="openPdfPreview(pattern.filePaths[0] as string)"
      />
    </div>
  </q-card>

  <!-- Edit/view dialog -->
  <q-dialog v-model="showDialog" v-if="modifyPattern">
    <GenericInputs
      v-model="modifyPattern"
      :schema="schema"
      :readonly="mode === 'view'"
      :loading="isActionLoading"
      :loading-label="t('common.saving')"
      @save="save"
      @cancel="cancel"
      @delete="deletePattern"
      @edit="mode = 'edit'"
      deletable
    />
  </q-dialog>

  <!-- PDF Preview dialog -->
  <PdfPreview v-model="showPdfPreview" :filePath="previewPath" />
</template>

<script setup lang="ts">
import type { Pattern } from 'src/types/extendedPattern';
import { ref, computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useSettingsStore } from 'src/stores/settingsStore';
import { formatCurrency } from 'src/utils';
import GenericInputs from '../generic/GenericInputs.vue';
import LoadingOverlay from '../generic/LoadingOverlay.vue';
import PdfThumbnail from './PdfThumbnail.vue';
import PdfPreview from './PdfPreview.vue';
import { emitSave, schema, emitCancel, emitDelete } from './models';
import { savePdfToDisk, generatePdfThumbnail } from 'src/utils';
import { usePatternStore } from 'src/stores/patternStore';

const { t } = useI18n();
const settings = useSettingsStore();

const props = defineProps<{ pattern: Pattern; readonly?: boolean }>();

const showDialog = ref(false);
const modifyPattern = ref<Pattern>();

/** Dialogstufe: `view` = schreibgeschützte Übersicht, `edit` = Formular. */
const mode = ref<'view' | 'edit'>('view');

/** State for the PDF preview dialog */
const showPdfPreview = ref(false);
const previewPath = ref<string | null>(null);

/** Reactive loading state from the pattern store. */
const patternStore = usePatternStore();
const isActionLoading = computed(() => patternStore.isSaving || patternStore.isDeleting);

/** Open the full PDF preview dialog for the given file path */
const openPdfPreview = (path: string) => {
  previewPath.value = path;
  showPdfPreview.value = true;
};

/** Open the dialog for this pattern: read-only overview first, then edit. */
const openPattern = () => {
  if (props.readonly) return;
  modifyPattern.value = props.pattern;
  mode.value = 'view';
  showDialog.value = true;
};

/**
 * Save the pattern after optional file upload.
 *
 * Instead of reading the PDF as base64 (which causes OOM on large files),
 * we save it directly to disk via the Tauri FS plugin, then pass only
 * the file path string to the backend.
 */
const save = async (pattern: Pattern, file: File | undefined = undefined) => {
  if (file) {
    pattern.filePath = await savePdfToDisk(file);
    await generatePdfThumbnail(pattern.filePath);
  }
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
<style lang="scss" scoped>
.card-fill {
  height: 100%;
}
</style>
