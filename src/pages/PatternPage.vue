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
        @save="save"
        @cancel="cancel"
        title="New Pattern"
      />
    </q-dialog>

    <!-- Floating action button -->
    <q-page-sticky position="bottom-right" :offset="[18, 18]">
      <q-btn
        class="glass-btn fab-glass glass-text"
        fab
        icon="add"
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
import type { Pattern } from 'src/types/extendedPattern';
import { savePdfToDisk } from 'src/utils';

const fab = ref({ ...emptyPattern });

const showAddPatternDialog = ref<boolean>(false);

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
  if (file) {
    // Write the file directly to disk — avoids base64 memory overhead
    pattern.filePath = await savePdfToDisk(file);
  }
  // fileData is no longer used (replaced by filePath)
  delete (pattern as Record<string, unknown>).fileData;
  await emitSave(pattern, showAddPatternDialog);
};

/** Close the add dialog without saving. */
const cancel = () => {
  emitCancel(undefined, showAddPatternDialog);
};
</script>
