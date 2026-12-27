<template>
  <q-page class="column page-content">
    <div class="row no-wrap q-col-gutter-md">
      <!-- Liste: ohne Auswahl volle Breite, ab md mit Auswahl schmaler -->
      <div class="col">
        <ProjectsList :selected-id="selectedId" :split-view="splitView" @activate="onActivate" />
      </div>

      <!-- Detailpanel (nur ab md und nur bei Auswahl) -->
      <div v-if="splitView" class="col-auto">
        <div class="detail-panel">
          <GenericInputs
            v-if="selectedProject"
            :model-value="selectedProject"
            :schema="schema"
            readonly
            @edit="openEditDialog"
            @cancel="clearSelection"
          />
        </div>
      </div>
    </div>

    <!-- Loading-Overlay für Speichern/Löschen -->
    <LoadingOverlay
      :loading="localSaving || deleting"
      :label="deleting ? t('common.deleting') : t('common.saving')"
    />

    <q-dialog v-model="showAddProjectDialog" class="entity-form-dialog">
      <GenericInputs
        v-model="fab"
        :schema="schema"
        :loading="projectStore.isLoading"
        :loading-label="t('common.saving')"
        @save="save"
        @cancel="cancel"
        :title="t('projects.new')"
      />
    </q-dialog>

    <!-- Ein Dialog pro Seite: Übersicht/Bearbeiten des ausgewählten Projekts -->
    <q-dialog v-model="showDialog" v-if="dialogModel" class="entity-form-dialog">
      <GenericInputs
        v-model="dialogModel"
        :schema="schema"
        :readonly="dialogMode === 'view'"
        :loading="projectStore.isLoading"
        :loading-label="t('common.saving')"
        @save="saveDialog"
        @cancel="cancelDialog"
        @delete="requestDelete"
        @edit="dialogMode = 'edit'"
        deletable
      />
    </q-dialog>

    <!-- Bestätigungsdialog vor dem endgültigen Löschen -->
    <q-dialog v-model="showConfirmDelete" persistent>
      <q-card class="glass border-radius-all">
        <q-card-section class="row items-center q-gutter-md">
          <q-icon name="warning" color="negative" size="3rem" />
          <div class="text-h6">{{ t('projects.deleteConfirmTitle') }}</div>
        </q-card-section>
        <q-card-section class="q-pt-none">
          <p>
            {{
              t('projects.deleteConfirmBody', { name: dialogModel?.name || t('projects.unknown') })
            }}
          </p>
          <p class="text-caption text-muted">{{ t('projects.deleteConfirmNote') }}</p>
        </q-card-section>
        <q-card-actions align="right">
          <q-btn
            flat
            :label="t('common.cancel')"
            color="primary"
            @click="showConfirmDelete = false"
          />
          <q-btn flat :label="t('common.delete')" color="negative" @click="confirmDelete" />
        </q-card-actions>
      </q-card>
    </q-dialog>

    <q-page-sticky position="bottom-right" :offset="[18, 18]">
      <q-btn
        class="glass-bg-primary fab-glass"
        fab
        icon="add"
        :aria-label="t('projects.new')"
        @click="openAddProjectDialog"
      >
        <q-tooltip>{{ t('shortcuts.new') }}</q-tooltip>
      </q-btn>
    </q-page-sticky>
  </q-page>
</template>

<script setup lang="ts">
/**
 * @file ProjectPage.vue
 *
 * Hauptseite für die Projekt-Verwaltung. Besitzt die Auswahl (`selectedId`) und
 * die Dialog-Session. Ab md erscheint bei Auswahl rechts ein Detailpanel; unter
 * md öffnet ein Kartenklick den Dialog in der Übersicht. Die Löschbestätigung
 * liegt hier (nicht mehr in der Karte), damit es nur einen Dialog pro Seite gibt.
 */
import ProjectsList from 'src/components/projects/ProjectsList.vue';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import {
  emitCancel,
  emitDelete,
  emitSave,
  emptyProject,
  schema,
} from 'src/components/projects/models';
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useQuasar } from 'quasar';
import { Project } from 'src/types/extendenProject';
import { useProjectStore } from 'src/stores/projectStore';
import { useGlobalShortcuts } from 'src/utils/shortcuts';

const { t } = useI18n();
const $q = useQuasar();

const projectStore = useProjectStore();

// ─── Auswahl (Master-Detail) ─────────────────────────────────
/** ID des ausgewählten Projekts; `null` = keine Auswahl. */
const selectedId = ref<number | null>(null);

/** Der angezeigte Datensatz wird aus dem Store abgeleitet (keine Kopie). */
const selectedProject = computed(() =>
  selectedId.value == null
    ? undefined
    : projectStore.projects.find((p) => p.id === selectedId.value),
);

/** Ab md und mit Auswahl: Liste + 360px-Panel nebeneinander. */
const splitView = computed(() => !$q.screen.lt.md && selectedProject.value != null);

// Auswahl aufheben, sobald der Datensatz aus der Liste verschwindet (Löschen) –
// nicht schon beim Klick auf „Löschen“.
watch(selectedProject, (project) => {
  if (selectedId.value != null && !project) selectedId.value = null;
});

const clearSelection = () => {
  selectedId.value = null;
};

// ─── Dialog-Session (Übersicht/Bearbeiten) ───────────────────
const showDialog = ref(false);
const dialogMode = ref<'view' | 'edit'>('view');
const dialogModel = ref<Project>();

/** Öffnet den Dialog mit einer Deep Copy in der schreibgeschützten Übersicht. */
const openDialogView = (id: number) => {
  const project = projectStore.projects.find((p) => p.id === id);
  if (!project) return;
  dialogModel.value = JSON.parse(JSON.stringify(project));
  dialogMode.value = 'view';
  showDialog.value = true;
};

const openEditDialog = () => {
  if (!selectedProject.value) return;
  dialogModel.value = JSON.parse(JSON.stringify(selectedProject.value));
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

const saveDialog = async (project: Project) => {
  localSaving.value = true;
  try {
    await emitSave(project, undefined, showDialog);
  } finally {
    localSaving.value = false;
  }
};

const cancelDialog = () => {
  emitCancel(dialogModel, showDialog);
};

// ─── Löschbestätigung ────────────────────────────────────────
/** Steuert die Sichtbarkeit des Lösch-Bestätigungsdialogs. */
const showConfirmDelete = ref(false);

/** Wird aufgerufen, wenn der Benutzer im Dialog auf "Löschen" klickt. */
const requestDelete = () => {
  showConfirmDelete.value = true;
};

/** Bestätigt das Löschen des Projekts. */
const confirmDelete = async () => {
  if (!dialogModel.value) return;
  deleting.value = true;
  try {
    await emitDelete(dialogModel.value, showDialog);
  } finally {
    deleting.value = false;
    showConfirmDelete.value = false;
  }
};

// ─── Anlege-Dialog ───────────────────────────────────────────
const fab = ref({ ...emptyProject });

const showAddProjectDialog = ref<boolean>(false);

/** Whether a save/delete operation is running (drives the loading overlay). */
const localSaving = ref(false);
const deleting = ref(false);

/**
 * Öffnet den Dialog zum Hinzufügen eines neuen Projekts.
 * Setzt das Formular auf leere Werte zurück (neue Objekt-Referenz),
 * damit alte Daten aus vorherigen Edit-Vorgängen nicht übernommen werden.
 */
const openAddProjectDialog = () => {
  fab.value = { ...emptyProject };
  showAddProjectDialog.value = true;
};

const save = async (project: Project) => {
  projectStore.isLoading = true;
  // Photo files are streamed to disk by GenericInputs before emitting save.
  await emitSave(project, undefined, showAddProjectDialog);
};

const cancel = () => {
  emitCancel(undefined, showAddProjectDialog);
};

// ─── Tastatur-Shortcuts ──────────────────────────────────────
useGlobalShortcuts({
  onNew: openAddProjectDialog,
  onEscape: clearSelection,
  isDialogOpen: () => showDialog.value || showAddProjectDialog.value || showConfirmDelete.value,
});
</script>
