<template>
  <div :class="`${classes} ${subclass}`">
    <!--
      Ein einzelner FabricSelect verwaltet die gesamte Auswahl interaktiv
      (multiple selection, inklusive Hinzufügen/Entfernen über q-select).
      Das v-model bindet direkt an das model-Array.
    -->
    <FabricSelect
      v-model="model"
      :forbiddenToShow="forbiddenFabrics"
    />
    <q-btn class="glass-btn" v-if="canAdd" @click="add">add</q-btn>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import FabricSelect from '../fabrics/FabricSelect.vue';

/**
 * Modell-Datentyp: Array von Fabric-Objekten mit fabricId und optionaler Länge.
 * Ein einzelner FabricSelect verwaltet die gesamte Liste interaktiv.
 */
const model = defineModel<Array<{ fabricId: number; length?: number | undefined }>>({ required: true, default: [] });

/**
 * Fügt einen leeren Fabric-Eintrag hinzu.
 */
const add = () => {
  const highestId = model.value.reduce((max, f) => Math.max(max, f.fabricId), 0);
  model.value.push({ fabricId: highestId + 1, length: undefined });
};

/**
 * "add"-Button ist nur sichtbar, wenn kein leerer Platzhalter-Eintrag existiert.
 * Ein Eintrag mit fabricId 0 gilt als leerer Platzhalter.
 */
const canAdd = computed(() => {
  return !model.value.some((f) => f.fabricId === 0);
});

/**
 * Liste aller aktuell ausgewählten fabricIds, damit FabricSelect sie sperren kann.
 */
const forbiddenFabrics = computed(() => {
  return model.value.map((f) => f.fabricId);
});

withDefaults(
  defineProps<{
    classes?: string;
    subclass?: string;
  }>(),
  {
    classes: '',
    subclass: '',
  },
);
</script>
