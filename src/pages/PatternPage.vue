<!--
PatternPage.vue - Page for managing sewing patterns.

Displays the PatternsList and provides a floating action button
for adding new patterns via a dialog.
-->
<template>
  <q-page class="column">
    <PatternsList />

    <!-- Dialog for adding a new pattern -->
    <q-dialog v-model="showAddPatternDialog">
      <GenericInputs
        v-model="fab"
        :schema="schema"
        :loading="saving"
        :loading-label="t('common.saving')"
        @save="save"
        @cancel="cancel"
        :title="t('patterns.new')"
      />
    </q-dialog>

    <!-- Floating action button -->
    <q-page-sticky position="bottom-right" :offset="[18, 18]">
      <q-btn
        class="glass-bg-primary fab-glass"
        fab
        icon="add"
        :aria-label="t('patterns.new')"
        @click="openAddPatternDialog"
      />
    </q-page-sticky>
  </q-page>
</template>

<script setup lang="ts">
import PatternsList from 'src/components/patterns/PatternsList.vue';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import { emitCancel, emitSave, emptyPattern, schema } from 'src/components/patterns/models';
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import type { Pattern } from 'src/types/extendedPattern';
import { savePdfToDisk, generatePdfThumbnail } from 'src/utils';

const { t } = useI18n();

const fab = ref({ ...emptyPattern });

const showAddPatternDialog = ref<boolean>(false);

/** Whether a save operation is running (drives the loading spinner). */
const saving = ref(false);

/**
 * Öffnet den Dialog zum Hinzufügen eines neuen Patterns.
 * Setzt das Formular auf leere Werte zurück (neue Objekt-Referenz),
 * damit alte Daten aus vorherigen Edit-Vorgängen nicht übernommen werden.
 */
const openAddPatternDialog = () => {
  fab.value = { ...emptyPattern };
  showAddPatternDialog.value = true;
};

/**
 * Save a new pattern with optional PDF file upload.
 *
 * Uses direct-to-disk file writing to avoid OOM on large PDFs.
 * See {@link savePdfToDisk} for details.
 *
 * @param pattern - The new pattern data
 * @param file - Optional File object for PDF upload
 */
const save = async (pattern: Pattern, file: File | undefined = undefined) => {
  saving.value = true;
  try {
    if (file) {
      pattern.filePath = await savePdfToDisk(file);
      await generatePdfThumbnail(pattern.filePath);
    }
    await emitSave(pattern, showAddPatternDialog);
  } finally {
    saving.value = false;
  }
};

/** Close the add dialog without saving. */
const cancel = () => {
  emitCancel(undefined, showAddPatternDialog);
};
</script>
