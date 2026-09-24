<!--
PatternsList.vue - List component for displaying all patterns.

Loads patterns from the store and renders them as PatternCard components.
-->
<template>
  <div class="column">
    <div v-if="patternStore.isLoading">
      <q-spinner color="primary" size="3rem" />
      <div>Loading...</div>
    </div>

    <div v-else class="column">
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
import { onBeforeMount } from 'vue';
import { usePatternStore } from 'src/stores/patternStore';
import PatternCard from './PatternCard.vue';

const patternStore = usePatternStore();

onBeforeMount(async () => {
  await patternStore.loadPatterns();
});
</script>
