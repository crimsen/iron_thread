<template>
  <!--
    FabricCard.vue
    Zeigt eine einzelne Fabric als Karte an. Bei Klick öffnet sich ein Dialog
    zum Bearbeiten/Löschen. Während der Speicher- und Lösch-Operationen wird
    ein LoadingOverlay eingeblendet.

    Design und Funktionalität orientieren sich an ProjectCard.vue und
    PatternCard.vue für ein einheitliches Erscheinungsbild.
  -->
  <div style="position: relative;">
    <!-- Loading-Overlay beim Speichern / Base64-Konvertierung -->
    <LoadingOverlay
      :loading="localSaving"
      label="Fabric wird gespeichert …"
      :absolute="true"
    />

    <!-- Loading-Overlay beim Löschen -->
    <LoadingOverlay
      :loading="fabricStore.isDeleting"
      label="Fabric wird gelöscht …"
      :absolute="true"
    />

    <q-card
      class="glass q-ma-sm border-radius-all"
      :class="{ 'stock-low-card': isLowStock }"
      v-ripple
      @click="openFabric"
      style="position: relative;"
    >
      <q-card-section horizontal>
        <!-- Fabric-Foto / Thumbnail -->
        <div class="col-auto">
          <q-img class="thumpnail border-radius-left" :src="image" style="width: 100px; height: 100px;" />
        </div>

        <div class="col">
          <!-- Titelzeile: Name prominent anzeigen -->
          <div class="row full-width">
            <div class="col-12 q-px-sm q-py-xs">
              <div class="text-h6 text-weight-bold text-primary">
                {{ fabric.name || 'Unnamed Fabric' }}
              </div>
            </div>
          </div>

          <!-- Metadaten: Length, Width, Producer, Type -->
          <div class="row full-width justify-center">
            <div class="col-6 q-px-sm q-py-xs">
              <q-input readonly :modelValue="fabric.length" label="Length (m)" dense />
            </div>
            <div class="col-6 q-px-sm q-py-xs">
              <q-input readonly :modelValue="fabric.width" label="Width (m)" dense />
            </div>
            <div class="col-6 q-px-sm q-py-xs">
              <q-input readonly :modelValue="fabric.producer" label="Producer" dense />
            </div>
            <div class="col-6 q-px-sm q-py-xs">
              <q-input readonly :modelValue="kindOfFabric?.name" label="Type" dense />
            </div>

            <!-- Verbrauch / Restbestand -->
            <div class="col-6 q-px-sm q-py-xs">
              <q-input readonly :modelValue="usedLength.toFixed(1)" label="Used (m)" dense />
            </div>
            <div class="col-6 q-px-sm q-py-xs">
              <q-input
                readonly
                :modelValue="remainingLength.toFixed(1)"
                :label="remainingLabel"
                dense
              >
                <template v-slot:append>
                  <!-- Warn-Icon bei niedrigem Bestand -->
                  <q-icon
                    v-if="isLowStock"
                    name="warning"
                    color="orange"
                    class="cursor-pointer"
                  >
                    <q-tooltip>Low Stock: Only {{ remainingLength.toFixed(1) }}m remaining!</q-tooltip>
                  </q-icon>
                </template>
              </q-input>
            </div>
          </div>

          <!-- Chips für Metadaten (ähnlich wie ProjectCard/PatternCard) -->
          <div class="row q-px-sm q-py-xs q-gutter-xs">
            <q-chip
              v-if="fabric.costs != null"
              size="sm"
              color="secondary"
              text-color="white"
              icon="euro"
            >
              {{ fabric.costs.toFixed(2) }} €
            </q-chip>
            <q-chip
              v-if="fabric.projects && fabric.projects.length > 0"
              size="sm"
              color="primary"
              text-color="white"
              icon="construction"
            >
              {{ fabric.projects.length }} Project(s)
            </q-chip>
            <q-chip
              v-if="isLowStock"
              size="sm"
              color="orange"
              text-color="white"
              icon="warning"
            >
              Low Stock
            </q-chip>
          </div>
        </div>
      </q-card-section>

      <!-- Quick-Action: Preview-Button bei vorhandenem Foto -->
      <div
        v-if="fabric.fotoPath"
        class="row justify-end q-pa-xs q-gutter-xs"
      >
        <q-btn
          flat
          dense
          size="sm"
          icon="image"
          color="primary"
          label="Photo"
          @click.stop="openFabric"
        />
      </div>
    </q-card>

    <q-dialog v-model="showDialog" v-if="modifyFabric">
      <GenericInputs
        v-model="modifyFabric"
        :schema="schema"
        @save="save"
        @cancel="cancel"
        @delete="deleteFabric"
        deletable
      />
    </q-dialog>
  </div>
</template>

<script setup lang="ts">
/**
 * @file FabricCard.vue
 *
 * Karten-Komponente für eine einzelne Fabric. Enthält einen Dialog zum
 * Bearbeiten/Löschen und zeigt LoadingOverlays während asynchroner
 * Operationen (Speichern inkl. Base64-Konvertierung, Löschen).
 */
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';
import { useFabricXProject } from 'src/stores/fabricXProject';
import { useFabricStore } from 'src/stores/fabricStore';
import type { Fabric } from 'src/types/extendedFabric';
import { computed, onBeforeMount, ref } from 'vue';
import { convertFileSrc } from '@tauri-apps/api/core';
import { debug } from '@tauri-apps/plugin-log';
import GenericInputs from '../generic/GenericInputs.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import { emitSave, schema, emitCancel, emitDelete } from './models';
import { toBase64 } from 'src/utils';
import { isFabricLowStock } from 'src/utils/fabricStock';

// ─── Stores ──────────────────────────────────────────────────
const kindOfFabricStore = useKindOfFabricStore();
const fabricXProjectStore = useFabricXProject();
const fabricStore = useFabricStore();

// ─── Props ───────────────────────────────────────────────────
const props = defineProps<{ fabric: Fabric; readonly?: boolean }>();

// ─── Lokales Loading für die Save-Operation ──────────────────
/**
 * Lokaler Loading-State für die Save-Operation (inkl. Base64-Konvertierung).
 * Ermöglicht es, das LoadingOverlay bereits während der Datei-Konvertierung
 * anzuzeigen, bevor der Store den isSaving-State setzt.
 */
const localSaving = ref(false);

// ─── Lifecycle ───────────────────────────────────────────────
onBeforeMount(async () => {
  await kindOfFabricStore.loadKindOfFabrics();
  await fabricXProjectStore.loadingFabricXProject();
  if (props.fabric.fotoPath) await debug(props.fabric.fotoPath);
});

// ─── Reaktive Werte ──────────────────────────────────────────
const kindOfFabric = computed(() => {
  return kindOfFabricStore.getKindOfFabricById(props.fabric.kindOfFabricId || -1);
});

const showDialog = ref(false);
const modifyFabric = ref<Fabric>();

/**
 * Öffnet den Editier-Dialog mit einer Deep Copy des Fabrics.
 * Eine Deep Copy verhindert, dass Änderungen am Dialog direkt das
 * Original im Store mutieren (wie in ProjectCard gehandhabt).
 */
const openFabric = () => {
  if (props.readonly) return;
  modifyFabric.value = JSON.parse(JSON.stringify(props.fabric));
  showDialog.value = true;
};

const image = computed(() => {
  if (props.fabric.fotoPath) {
    const letVal = convertFileSrc(props.fabric.fotoPath);
    return letVal;
  }
  return '/upload_fabric.png';
});

// ─── Save / Cancel / Delete ──────────────────────────────────

/**
 * Speichert eine Fabric. Zeigt während der Base64-Konvertierung
 * und des API-Aufrufs ein LoadingOverlay an.
 */
const save = async (fabric: Fabric, file: File | undefined = undefined) => {
  localSaving.value = true;
  try {
    if (file) {
      const full_base64 = await toBase64(file);
      fabric.fileData = full_base64.split(',')[1] as string;
    }
    await emitSave(fabric, showDialog);
  } finally {
    localSaving.value = false;
  }
};

const cancel = () => {
  emitCancel(modifyFabric, showDialog);
};

/**
 * Löscht eine Fabric über den Store.
 * Der Loading-State wird über `fabricStore.isDeleting` gesteuert.
 */
const deleteFabric = async (fabric: Fabric) => {
  await emitDelete(fabric, showDialog);
};

// ─── Berechnungen für Verbrauch / Restbestand ────────────────

/**
 * Verbrauchte Länge des Stoffes über alle Projekte hinweg.
 * Summiert fabricLength aus fabricXProject für diese fabricId.
 */
const usedLength = computed(() => {
  return fabricXProjectStore.getUsageByFabricId(props.fabric.id || -1);
});

/**
 * Verbleibende Länge: Gesamtlänge minus verbrauchte Länge.
 * Wird nie negativ (Minimum 0).
 * Die eigentliche Berechnungslogik liegt zentral in `src/utils/fabricStock.ts`,
 * damit Dashboard und FabricCard identisch rechnen.
 */
const remainingLength = computed(() => {
  return Math.max(0, (props.fabric.length ?? 0) - usedLength.value);
});

/**
 * Kennzeichnet "Low Stock" über die zentrale Logik aus `src/utils/fabricStock.ts`:
 * - Weniger als 10 % der Gesamtlänge sind übrig ODER
 * - Weniger als 0,5 Meter sind übrig
 * Die Priorität hat der Restbestand (abzüglich Verbrauch), nicht die Gesamtlänge.
 */
const isLowStock = computed(() => {
  return isFabricLowStock(props.fabric.length ?? 0, remainingLength.value);
});

/**
 * Dynamisches Label für das "Remaining"-Feld.
 * Zeigt "Left (m)" im Normalzustand und "Left (m) ⚠" bei niedrigem Bestand.
 */
const remainingLabel = computed(() => {
  return isLowStock.value ? 'Left (m) ⚠' : 'Left (m)';
});
</script>
<style lang="scss" scoped>
/**
 * CSS-Klasse für Karten mit niedrigem Stoffbestand.
 * Hebt die Karte mit einem orangefarbenen Rahmen hervor.
 */
.stock-low-card {
  border: 2px solid orange !important;
  box-shadow: 0 0 8px rgba(255, 165, 0, 0.5);
}
</style>
