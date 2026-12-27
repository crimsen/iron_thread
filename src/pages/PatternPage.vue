<!--
PatternPage.vue - Page for managing sewing patterns.

Displays the PatternsList and provides a floating action button
for adding new patterns via a dialog. Owns the selection (`selectedId`) and the
dialog session: ab md erscheint bei Auswahl rechts ein Detailpanel; unter md
öffnet ein Kartenklick den Dialog in der Übersicht. Der Anlege-Dialog, der FAB
und die PDF-Übergabe bleiben getrennt.
-->
<template>
  <q-page class="column page-content">
    <div class="row no-wrap q-col-gutter-md">
      <!-- Liste: ohne Auswahl volle Breite, ab md mit Auswahl schmaler -->
      <div class="col">
        <PatternsList :selected-id="selectedId" :split-view="splitView" @activate="onActivate" />
      </div>

      <!-- Detailpanel (nur ab md und nur bei Auswahl) -->
      <div v-if="splitView" class="col-auto">
        <div class="detail-panel">
          <GenericInputs
            v-if="selectedPattern"
            :model-value="selectedPattern"
            :schema="schema"
            readonly
            @edit="openEditDialog"
            @cancel="clearSelection"
          />
        </div>
      </div>
    </div>

    <!-- Dialog for adding a new pattern -->
    <q-dialog v-model="showAddPatternDialog" class="entity-form-dialog">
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

    <!-- Ein Dialog pro Seite: Übersicht/Bearbeiten des ausgewählten Musters -->
    <q-dialog v-model="showDialog" v-if="dialogModel" class="entity-form-dialog">
      <GenericInputs
        v-model="dialogModel"
        :schema="schema"
        :readonly="dialogMode === 'view'"
        :loading="saving"
        :loading-label="t('common.saving')"
        @save="saveDialog"
        @cancel="cancelDialog"
        @delete="deleteDialog"
        @edit="dialogMode = 'edit'"
        deletable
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
      >
        <q-tooltip>{{ t('shortcuts.new') }}</q-tooltip>
      </q-btn>
    </q-page-sticky>
  </q-page>
</template>

<script setup lang="ts">
/**
 * @file PatternPage.vue
 *
 * Hauptseite für die Schnittmuster-Verwaltung. Besitzt die Auswahl (`selectedId`)
 * und die Dialog-Session. Ab md erscheint bei Auswahl rechts ein Detailpanel;
 * unter md öffnet ein Kartenklick den Dialog in der Übersicht. Der Anlege-Dialog,
 * der FAB und die PDF-Übergabe (Handoff) bleiben unverändert.
 */
import PatternsList from 'src/components/patterns/PatternsList.vue';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import {
  emitCancel,
  emitDelete,
  emitSave,
  emptyPattern,
  schema,
} from 'src/components/patterns/models';
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useQuasar } from 'quasar';
import type { Pattern } from 'src/types/extendedPattern';
import { usePatternStore } from 'src/stores/patternStore';
import { clearOpenedFiles, useOpenedFilesStore } from 'src/stores/openedFilesStore';
import { useGlobalShortcuts } from 'src/utils/shortcuts';

const { t } = useI18n();
const $q = useQuasar();
const patternStore = usePatternStore();

// ─── Auswahl (Master-Detail) ─────────────────────────────────
/** ID des ausgewählten Musters; `null` = keine Auswahl. */
const selectedId = ref<number | null>(null);

/** Der angezeigte Datensatz wird aus dem Store abgeleitet (keine Kopie). */
const selectedPattern = computed(() =>
  selectedId.value == null
    ? undefined
    : patternStore.patterns.find((p) => p.id === selectedId.value),
);

/** Ab md und mit Auswahl: Liste + 360px-Panel nebeneinander. */
const splitView = computed(() => !$q.screen.lt.md && selectedPattern.value != null);

// Auswahl aufheben, sobald der Datensatz aus der Liste verschwindet (Löschen) –
// nicht schon beim Klick auf „Löschen“.
watch(selectedPattern, (pattern) => {
  if (selectedId.value != null && !pattern) selectedId.value = null;
});

const clearSelection = () => {
  selectedId.value = null;
};

// ─── Dialog-Session (Übersicht/Bearbeiten) ───────────────────
const showDialog = ref(false);
const dialogMode = ref<'view' | 'edit'>('view');
const dialogModel = ref<Pattern>();

/** Öffnet den Dialog mit einer Deep Copy in der schreibgeschützten Übersicht. */
const openDialogView = (id: number) => {
  const pattern = patternStore.patterns.find((p) => p.id === id);
  if (!pattern) return;
  dialogModel.value = JSON.parse(JSON.stringify(pattern));
  dialogMode.value = 'view';
  showDialog.value = true;
};

const openEditDialog = () => {
  if (!selectedPattern.value) return;
  dialogModel.value = JSON.parse(JSON.stringify(selectedPattern.value));
  dialogMode.value = 'edit';
  showDialog.value = true;
};

/**
 * Kartenaktivierung: unter md die Übersicht als Dialog, ab md nur auswählen.
 * Die Entscheidung fällt bei jeder Aktivierung anhand der aktuellen Breite.
 */
const onActivate = (id: number) => {
  if ($q.screen.lt.md) {
    openDialogView(id);
  } else {
    selectedId.value = id;
  }
};

const saveDialog = async (pattern: Pattern) => {
  saving.value = true;
  try {
    await emitSave(pattern, showDialog);
  } finally {
    saving.value = false;
  }
};

const cancelDialog = () => {
  emitCancel(dialogModel, showDialog);
};

const deleteDialog = async (pattern: Pattern) => {
  await emitDelete(pattern, showDialog);
};

// ─── Anlege-Dialog ───────────────────────────────────────────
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

// ─── Tastatur-Shortcuts ──────────────────────────────────────
useGlobalShortcuts({
  onNew: openAddPatternDialog,
  onEscape: clearSelection,
  isDialogOpen: () => showDialog.value || showAddPatternDialog.value,
});
</script>
