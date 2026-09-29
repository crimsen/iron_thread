<template>
  <!--
    FabricsList.vue
    Zeigt alle Fabrics als Karten im Raster an.
    Während des initialen Ladens wird ein LoadingOverlay mit Label eingeblendet.
  -->
  <div class="fabrics-list-wrapper" style="position: relative; min-height: 100px;">
    <!-- Loading-Overlay beim initialen Laden -->
    <LoadingOverlay :loading="fabricStore.isLoading" label="Fabrics werden geladen …" />

    <!-- Fabric-Karten-Raster -->
    <div
      class="row q-gutter-xs justify-center"
      v-for="(fabric, index) in fabricStore.fabrics"
      :key="`fabric-${index}`"
    >
      <div class="col">
        <FabricCard :fabric="fabric" />
      </div>
    </div>

    <!-- Hinweis, wenn keine Fabrics vorhanden sind -->
    <div
      v-if="!fabricStore.isLoading && fabricStore.fabrics.length === 0"
      class="text-center q-pa-md text-grey"
    >
      Keine Fabrics vorhanden. Füge eine neue Fabric hinzu.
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
