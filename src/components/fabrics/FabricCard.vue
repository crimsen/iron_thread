<template>
  <q-card
    class="glass q-ma-sm border-radius-all"
    :class="{ 'stock-low-card': isLowStock }"
    v-ripple
    @click="openFabric"
  >
    <q-card-section horizontal>
      <div class="col-auto">
        <q-img class="thumpnail border-radius-left" :src="image" />
      </div>

      <div class="col">
        <div class="row full-width justify-center">
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="fabric.length" label="Length (m)" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="fabric.width" label="Width (m)" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="fabric.producer" label="Producer" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="kindOfFabric?.name" label="Type" />
          </div>

          <!-- Verbrauch / Restbestand -->
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="usedLength.toFixed(1)" label="Used (m)" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input
              readonly
              :modelValue="remainingLength.toFixed(1)"
              :label="remainingLabel"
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
      </div>
    </q-card-section>
  </q-card>
  <q-dialog v-model="showDialog" v-if="modifyFabric">
    <GenericInputs v-model="modifyFabric" :schema="schema" @save="save" @cancel="cancel" @delete="deleteFabric"
      deletable />
  </q-dialog>
</template>

<script setup lang="ts">
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';
import { useFabricXProject } from 'src/stores/fabricXProject';
import type { Fabric } from 'src/types/extendedFabric';
import { computed, onBeforeMount, ref } from 'vue';
import { convertFileSrc } from '@tauri-apps/api/core';
import { debug } from '@tauri-apps/plugin-log';
import GenericInputs from '../generic/GenericInputs.vue';
import { emitSave, schema, emitCancel, emitDelete } from './models';
import { toBase64 } from 'src/utils';

onBeforeMount(async () => {
  await kindOfFabricStore.loadKindOfFabrics();
  await fabricXProjectStore.loadingFabricXProject();
  if (props.fabric.fotoPath) await debug(props.fabric.fotoPath);
});

const props = defineProps<{ fabric: Fabric; readonly?: boolean }>();

const kindOfFabric = computed(() => {
  return kindOfFabricStore.getKindOfFabricById(props.fabric.kindOfFabricId || -1);
});

const showDialog = ref(false);
const modifyFabric = ref<Fabric>();

const openFabric = () => {
  if (props.readonly) return;
  modifyFabric.value = props.fabric;
  showDialog.value = true;
};

const image = computed(() => {
  if (props.fabric.fotoPath) {
    const letVal = convertFileSrc(props.fabric.fotoPath);
    return letVal;
  }
  return '/upload_fabric.png';
});

const save = async (fabric: Fabric, file: File | undefined = undefined) => {
  if (file) {
    const full_base64 = await toBase64(file);
    fabric.fileData = full_base64.split(',')[1] as string;
  }
  await emitSave(fabric, showDialog);
};

const cancel = () => {
  emitCancel(modifyFabric, showDialog);
};

const fabricXProjectStore = useFabricXProject();

/**
 * Verbrauchte Länge des Stoffes über alle Projekte hinweg.
 * Summiert fabricLength aus fabricXProject für diese fabricId.
 */
const usedLength = computed(() => {
  return fabricXProjectStore.getUsageByFabricId(props.fabric.id || -1);
});

/**
 * Verbleibende Länge: Gesamtlänge minus verbrauchte Länge.
 * Kann negativ werden, falls mehr verbraucht als vorhanden ist.
 */
const remainingLength = computed(() => {
  return Math.max(0, (props.fabric.length ?? 0) - usedLength.value);
});

/**
 * Schwellwert für "Low Stock": 
 * - Weniger als 10 % der Gesamtlänge sind übrig ODER
 * - Weniger als 0.5 Meter sind übrig
 */
const isLowStock = computed(() => {
  const total = props.fabric.length ?? 0;
  if (total <= 0) return false;
  const remaining = remainingLength.value;
  return remaining < total * 0.1 || remaining < 0.5;
});

/**
 * Dynamisches Label für das "Remaining"-Feld.
 * Zeigt "Left (m)" im Normalzustand und "Left (m) ⚠" bei niedrigem Bestand.
 */
const remainingLabel = computed(() => {
  return isLowStock.value ? 'Left (m) ⚠' : 'Left (m)';
});

const kindOfFabricStore = useKindOfFabricStore();

const deleteFabric = async (fabric: Fabric) => {
  await emitDelete(fabric, showDialog);
};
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
