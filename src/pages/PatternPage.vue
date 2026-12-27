<!--
PatternPage.vue - Page for managing sewing patterns.

Displays the PatternsList and provides a floating action button
for adding new patterns via a dialog.
-->
<template>
  <q-page class="column page-content">
    <PatternsList />

    <!-- Dialog for adding a new pattern -->
    <q-dialog v-model="showAddPatternDialog">
      <GenericInputs
        v-model="fab"
        :schema="schema"
        :loading="saving"
        :loading-label="t('common.saving')"
        :initial-new-paths="handoffPaths"
        :initial-names="handoffNames"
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
import { ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import type { Pattern } from 'src/types/extendedPattern';
import { clearOpenedFiles, useOpenedFilesStore } from 'src/stores/openedFilesStore';

const { t } = useI18n();

const fab = ref({ ...emptyPattern });

const showAddPatternDialog = ref<boolean>(false);

/** Whether a save operation is running (drives the loading spinner). */
const saving = ref(false);

/** PDF paths carried from a pending OS handoff into the add dialog. */
const handoffPaths = ref<string[]>([]);

/** Original names for those handed-over PDFs (absolute path → name). */
const handoffNames = ref<Record<string, string>>({});

const openedFiles = useOpenedFilesStore();

/**
 * Öffnet den Dialog zum Hinzufügen eines neuen Patterns.
 * Setzt das Formular auf leere Werte zurück (neue Objekt-Referenz),
 * damit alte Daten aus vorherigen Edit-Vorgängen nicht übernommen werden.
 */
const openAddPatternDialog = () => {
  fab.value = { ...emptyPattern };
  handoffPaths.value = [];
  handoffNames.value = {};
  showAddPatternDialog.value = true;
};

/** Open the add dialog prefilled with the PDFs received from an OS handoff. */
const openFromHandoff = () => {
  handoffPaths.value = openedFiles.pending.map((entry) => entry.path);
  handoffNames.value = Object.fromEntries(
    openedFiles.pending.filter((entry) => entry.name).map((entry) => [entry.path, entry.name!]),
  );
  clearOpenedFiles();
  fab.value = { ...emptyPattern };
  showAddPatternDialog.value = true;
};

// Handle both a cold start (handoff set before this page mounts) and a warm start.
watch(
  () => openedFiles.handoff,
  (handoff) => {
    if (handoff) openFromHandoff();
  },
  { immediate: true },
);

/**
 * Save a new pattern. The PDF (and its thumbnail) is written by {@link GenericFile}
 * at selection time, so saving only persists the DB record.
 *
 * @param pattern - The new pattern data
 */
const save = async (pattern: Pattern) => {
  saving.value = true;
  try {
    await emitSave(pattern, showAddPatternDialog);
  } finally {
    saving.value = false;
    handoffPaths.value = [];
    handoffNames.value = {};
    clearOpenedFiles();
  }
};

/** Close the add dialog without saving. */
const cancel = () => {
  emitCancel(undefined, showAddPatternDialog);
  handoffPaths.value = [];
  handoffNames.value = {};
  clearOpenedFiles();
};
</script>
