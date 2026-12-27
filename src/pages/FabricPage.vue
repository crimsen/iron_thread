<template>
  <q-page class="column page-content">
    <FabricsList />

    <!-- Loading-Overlay beim Speichern einer neuen Fabric (inkl. Base64-Konvertierung) -->
    <LoadingOverlay :loading="localSaving" :label="t('common.saving')" />

    <q-dialog v-model="showAddFabricDialog">
      <GenericInputs
        v-model="fab"
        :schema="schema"
        @save="save"
        @cancel="cancel"
        :title="t('fabrics.new')"
      />
    </q-dialog>

    <q-page-sticky position="bottom-right" :offset="[18, 18]">
      <q-btn
        class="glass-bg-primary fab-glass"
        fab
        icon="add"
        :aria-label="t('fabrics.new')"
        @click="openAddFabricDialog"
      />
    </q-page-sticky>
  </q-page>
</template>

<script setup lang="ts">
/**
 * @file FabricPage.vue
 *
 * Hauptseite für Fabric-Verwaltung. Zeigt die FabricsList und enthält
 * einen Dialog zum Anlegen neuer Fabrics. Während des Speicherns und
 * der Base64-Konvertierung wird ein LoadingOverlay eingeblendet.
 */
import FabricsList from 'src/components/fabrics/FabricsList.vue';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import { emitCancel, emitSave, emptyFabric, schema } from 'src/components/fabrics/models';
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import type { Fabric } from 'src/types/extendedFabric';
import { useFabricStore } from 'src/stores/fabricStore';

const { t } = useI18n();
const fabricStore = useFabricStore();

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

/**
 * Lokaler Loading-State für die Speicher-Operation.
 * Deckt sowohl die Base64-Konvertierung als auch den API-Aufruf ab.
 */
const localSaving = ref(false);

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
</script>
