<!--
PatternsList.vue - List component for displaying all patterns.

Loads patterns from the store and renders them as PatternCard components.
-->
<template>
  <div class="column" style="position: relative; min-height: 200px">
    <!-- Loading-Overlay während des initialen Ladens der Patterns -->
    <LoadingOverlay
      :loading="patternStore.isLoading"
      label="Loading patterns..."
      :absolute="true"
    />

    <div v-if="!patternStore.isLoading" class="column">
      <!-- No patterns yet -->
      <div v-if="patternStore.patterns.length === 0" class="text-center q-pa-md">
        <q-icon name="content_paste" size="3rem" color="grey" />
        <div class="text-grey q-mt-sm">No patterns yet. Click the + button to add one.</div>
      </div>

      <!-- Pattern cards -->
      <PatternCard
        v-for="pattern in patternStore.patterns"
        :key="pattern.id"
        :pattern="pattern"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
/**
 * @file PatternsList.vue
 *
 * List component for displaying all patterns.
 * Loads patterns from the Pinia store on mount and renders them as PatternCard components.
 * Shows a LoadingOverlay during the initial fetch and an empty-state message when no patterns exist.
 */

import { onBeforeMount } from 'vue';
import { usePatternStore } from 'src/stores/patternStore';
import LoadingOverlay from '../generic/LoadingOverlay.vue';
import PatternCard from './PatternCard.vue';

const patternStore = usePatternStore();

onBeforeMount(async () => {
  await patternStore.loadPatterns();
});
</script>
