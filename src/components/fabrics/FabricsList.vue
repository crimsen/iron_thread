<template>
  <!--
    FabricsList.vue
    Zeigt alle Fabrics als Karten im Raster an.
    Während des initialen Ladens wird ein LoadingOverlay mit Label eingeblendet.

    Design und Funktionalität sind an PatternsList.vue und ProjectsList.vue
    angelehnt für ein einheitliches Erscheinungsbild.
  -->
  <div class="column" style="position: relative; min-height: 200px">
    <!-- Loading-Overlay beim initialen Laden -->
    <LoadingOverlay
      :loading="fabricStore.isLoading"
      label="Fabrics werden geladen …"
      :absolute="true"
    />

    <!-- Fabric-Liste wird nur angezeigt, wenn NICHT geladen wird -->
    <div v-if="!fabricStore.isLoading" class="column">
      <!-- Leerzustand: wenn keine Fabrics vorhanden sind -->
      <div
        v-if="fabricStore.fabrics.length === 0"
        class="text-center q-pa-md"
      >
        <q-icon name="inventory_2" size="3rem" color="grey" />
        <div class="text-grey q-mt-sm">Keine Fabrics vorhanden. Klicke auf den + Button, um eine neue Fabric hinzuzufügen.</div>
      </div>

      <!-- Fabric-Karten in einem einheitlichen Raster -->
      <div
        v-else
        class="row q-gutter-xs justify-center"
        v-for="fabric in fabricStore.fabrics"
        :key="fabric.id ?? `fabric-${Math.random()}`"
      >
        <div class="col">
          <FabricCard :fabric="fabric" />
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
/**
 * @file FabricsList.vue
 *
 * Listet alle vorhandenen Fabrics als Karten auf.
 * Nutzt den `fabricStore`, um die Daten asynchron zu laden,
 * und zeigt während des Ladevorgangs ein LoadingOverlay an.
 */
import { useFabricStore } from 'src/stores/fabricStore';
import FabricCard from './FabricCard.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import { onBeforeMount } from 'vue';

const fabricStore = useFabricStore();

onBeforeMount(async () => {
  await fabricStore.loadFabrics();
});
</script>
