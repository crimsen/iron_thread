<!--
PatternsList.vue - List component for displaying all patterns.

Loads patterns from the store and renders them as PatternCard components.
-->
<template>
  <div class="column" style="position: relative; min-height: 200px">
    <LoadingOverlay
      :loading="patternStore.isLoading && patternStore.patterns.length === 0"
      :label="t('patterns.loading')"
      :absolute="true"
    />

    <div v-if="!patternStore.isLoading || patternStore.patterns.length > 0" class="column">
      <!-- Leerzustand -->
      <div v-if="patternStore.patterns.length === 0" class="empty-state text-center q-pa-xl">
        <q-icon name="content_paste" size="3.5rem" color="grey-5" />
        <div class="empty-title q-mt-md">{{ t('patterns.empty') }}</div>
        <div class="text-muted q-mt-xs">{{ t('patterns.emptyHint') }}</div>
      </div>

      <!-- Pattern cards -->
      <div v-else class="row q-col-gutter-sm q-pa-sm">
        <div
          v-for="pattern in patternStore.patterns"
          :key="pattern.id"
          class="col-xs-12 col-sm-6 col-md-4 col-lg-3"
        >
          <PatternCard :pattern="pattern" />
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
/**
 * @file PatternsList.vue
 *
 * List component for displaying all patterns.
 * Loads patterns from the Pinia store on mount and renders them as PatternCard
 * components. Shows a LoadingOverlay during the initial fetch and an empty-state
 * message when no patterns exist.
 */

import { onBeforeMount } from 'vue';
import { useI18n } from 'vue-i18n';
import { usePatternStore } from 'src/stores/patternStore';
import LoadingOverlay from '../generic/LoadingOverlay.vue';
import PatternCard from './PatternCard.vue';

const { t } = useI18n();
const patternStore = usePatternStore();

onBeforeMount(async () => {
  await patternStore.loadPatterns();
});
</script>

<style scoped>
.empty-title {
  font-size: 1.05rem;
  font-weight: 600;
  color: var(--it-text);
}
.text-muted {
  color: var(--it-text-muted);
}
</style>
