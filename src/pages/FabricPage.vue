<template>
  <q-page class="column page-content">
    <div class="row no-wrap q-col-gutter-md">
      <!-- Liste: ohne Auswahl volle Breite, ab md mit Auswahl schmaler -->
      <div class="col">
        <FabricsList :selected-id="selectedId" :split-view="splitView" @activate="onActivate" />
      </div>

      <!-- Detailpanel (nur ab md und nur bei Auswahl) -->
      <div v-if="splitView" class="col-auto">
        <div class="detail-panel">
          <GenericInputs
            v-if="selectedFabric"
            :model-value="selectedFabric"
            :schema="schema"
            readonly
            @edit="openEditDialog"
            @cancel="clearSelection"
          />
        </div>
      </div>
    </div>

    <!-- Loading-Overlay beim Speichern (inkl. Base64-Konvertierung) -->
    <LoadingOverlay :loading="localSaving" :label="t('common.saving')" />

    <q-dialog v-model="showAddFabricDialog" class="entity-form-dialog">
      <GenericInputs
        v-model="fab"
        :schema="schema"
        @save="save"
        @cancel="cancel"
        :title="t('fabrics.new')"
      />
    </q-dialog>

    <!-- Ein Dialog pro Seite: Übersicht/Bearbeiten des ausgewählten Stoffes -->
    <q-dialog v-model="showDialog" v-if="dialogModel" class="entity-form-dialog">
      <GenericInputs
        v-model="dialogModel"
        :schema="schema"
        :readonly="dialogMode === 'view'"
        @save="saveDialog"
        @cancel="cancelDialog"
        @delete="deleteDialog"
        @edit="dialogMode = 'edit'"
        deletable
      />
    </q-dialog>

    <q-page-sticky position="bottom-right" :offset="[18, 18]">
      <q-btn
        class="glass-bg-primary fab-glass"
        fab
        icon="add"
        :aria-label="t('fabrics.new')"
        @click="openAddFabricDialog"
      >
        <q-tooltip>{{ t('shortcuts.new') }}</q-tooltip>
      </q-btn>
    </q-page-sticky>
  </q-page>
</template>

<script setup lang="ts">
/**
 * @file FabricPage.vue
 *
 * Hauptseite für Fabric-Verwaltung. Besitzt die Auswahl (`selectedId`) und die
 * Dialog-Session. Ab md erscheint bei Auswahl rechts ein Detailpanel; unter md
 * öffnet ein Kartenklick den Dialog in der Übersicht. Der Anlege-Dialog, der
 * FAB und das LoadingOverlay bleiben.
 */
import FabricsList from 'src/components/fabrics/FabricsList.vue';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import {
  emitCancel,
  emitDelete,
  emitSave,
  emptyFabric,
  schema,
} from 'src/components/fabrics/models';
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { Notify, useQuasar } from 'quasar';
import type { Fabric } from 'src/types/extendedFabric';
import { useFabricStore } from 'src/stores/fabricStore';
import { useGlobalShortcuts } from 'src/utils/shortcuts';

const { t } = useI18n();
const $q = useQuasar();
const fabricStore = useFabricStore();

/**
 * Lokaler Loading-State für die Speicher-Operation.
 * Deckt sowohl die Base64-Konvertierung als auch den API-Aufruf ab.
 */
const localSaving = ref(false);

// ─── Auswahl (Master-Detail) ─────────────────────────────────
/** ID des ausgewählten Stoffes; `null` = keine Auswahl. */
const selectedId = ref<string | null>(null);

/** Der angezeigte Datensatz wird aus dem Store abgeleitet (keine Kopie). */
const selectedFabric = computed(() =>
  selectedId.value == null ? undefined : fabricStore.fabrics.find((f) => f.id === selectedId.value),
);

/** Ab md und mit Auswahl: Liste + 360px-Panel nebeneinander. */
const splitView = computed(() => !$q.screen.lt.md && selectedFabric.value != null);

// Auswahl aufheben, sobald der Datensatz aus der Liste verschwindet
// (Löschen/Ausblenden) – nicht schon beim Klick auf „Löschen“.
watch(selectedFabric, (fabric) => {
  if (selectedId.value != null && !fabric) selectedId.value = null;
});

const clearSelection = () => {
  selectedId.value = null;
};

// ─── Dialog-Session (Übersicht/Bearbeiten) ───────────────────
const showDialog = ref(false);
const dialogMode = ref<'view' | 'edit'>('view');
const dialogModel = ref<Fabric>();

/** Öffnet den Dialog mit einer Deep Copy in der schreibgeschützten Übersicht. */
const openDialogView = (id: string) => {
  const fabric = fabricStore.fabrics.find((f) => f.id === id);
  if (!fabric) return;
  dialogModel.value = JSON.parse(JSON.stringify(fabric));
  dialogMode.value = 'view';
  showDialog.value = true;
};

const openEditDialog = () => {
  if (!selectedFabric.value) return;
  dialogModel.value = JSON.parse(JSON.stringify(selectedFabric.value));
  dialogMode.value = 'edit';
  showDialog.value = true;
};

/**
 * Kartenaktivierung: unter md die Übersicht als Dialog, ab md nur auswählen.
 * Die Entscheidung fällt bei jeder Aktivierung anhand der aktuellen Breite.
 */
const onActivate = (id: string) => {
  if ($q.screen.lt.md) {
    openDialogView(id);
  } else {
    selectedId.value = id;
  }
};

const saveDialog = async (fabric: Fabric) => {
  localSaving.value = true;
  try {
    await emitSave(fabric, showDialog);
  } finally {
    localSaving.value = false;
  }
};

const cancelDialog = () => {
  emitCancel(dialogModel, showDialog);
};

const deleteDialog = async (fabric: Fabric) => {
  const hidden = await emitDelete(fabric, showDialog);
  if (hidden) {
    // The fabric is still used by a project, so it was only hidden.
    Notify.create({
      message: t('fabrics.hiddenNotice'),
      icon: 'visibility_off',
      color: 'primary',
    });
  }
};

// ─── Anlege-Dialog ───────────────────────────────────────────
const fab = ref({ ...emptyFabric });

const showAddFabricDialog = ref<boolean>(false);

/**
 * Öffnet den Dialog zum Hinzufügen einer neuen Fabric.
 * Setzt das Formular auf leere Werte zurück, um zu verhindern,
 * dass alte Werte aus vorherigen Editier-Dialogen übernommen werden.
 * Erzeugt eine neue Objekt-Referenz, damit der watch in GenericInputs
 * die Aktualisierung von modelCopy auslöst.
 */
const openAddFabricDialog = () => {
  fab.value = { ...emptyFabric };
  showAddFabricDialog.value = true;
};

const save = async (fabric: Fabric) => {
  localSaving.value = true;
  try {
    // Photo file is streamed to disk by GenericInputs before emitting save.
    await emitSave(fabric, showAddFabricDialog);
  } finally {
    localSaving.value = false;
  }
};

const cancel = () => {
  emitCancel(undefined, showAddFabricDialog);
};

// ─── Tastatur-Shortcuts ──────────────────────────────────────
useGlobalShortcuts({
  onNew: openAddFabricDialog,
  onEscape: clearSelection,
  isDialogOpen: () => showDialog.value || showAddFabricDialog.value,
});
</script>
