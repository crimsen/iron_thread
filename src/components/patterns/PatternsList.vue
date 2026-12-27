<!--
PatternsList.vue - List component for displaying all patterns.

Loads patterns from the store and renders them as PatternCard components.
-->
<template>
  <div
    ref="listRoot"
    class="column"
    style="position: relative; min-height: 200px"
    @keydown="onListKeydown"
  >
    <LoadingOverlay
      :loading="patternStore.isLoading && patternStore.patterns.length === 0"
      :label="t('patterns.loading')"
      :absolute="true"
    />

    <div v-if="!patternStore.isLoading || patternStore.patterns.length > 0" class="column">
      <!-- Listenkopf: Ansicht-Umschalter -->
      <div class="row items-center justify-end q-px-sm">
        <q-btn-toggle
          v-model="view"
          dense
          flat
          no-caps
          toggle-color="primary"
          :options="viewOptions"
          :aria-label="t('list.view.label')"
        />
      </div>

      <!-- Leerzustand -->
      <div v-if="patternStore.patterns.length === 0" class="empty-state text-center q-pa-xl">
        <q-icon name="content_paste" size="3.5rem" color="grey-5" />
        <div class="empty-title q-mt-md">{{ t('patterns.empty') }}</div>
        <div class="text-muted q-mt-xs">{{ t('patterns.emptyHint') }}</div>
      </div>

      <!-- Pattern-Karten im Raster. Im Split-View (Detailpanel offen) schmaler:
           1 Spalte ab md, 2 ab lg. -->
      <div v-else-if="settings.patternView === 'grid'" class="row q-col-gutter-sm q-pa-sm">
        <div
          v-for="pattern in patternStore.patterns"
          :key="pattern.id"
          :class="splitView ? 'col-12 col-lg-6' : 'col-xs-12 col-sm-6 col-md-4 col-lg-3'"
        >
          <PatternCard
            :pattern="pattern"
            :selected="pattern.id === selectedId"
            @activate="emits('activate', $event)"
          />
        </div>
      </div>

      <!-- Kompakte Liste (Ansicht „Liste"): gleiche Aktivierung/Auswahl wie die Karte. -->
      <div v-else class="q-pa-sm">
        <q-list class="glass border-radius-all">
          <q-item
            v-for="pattern in patternStore.patterns"
            :key="pattern.id"
            clickable
            v-ripple
            tabindex="0"
            role="button"
            data-focusable-card
            :class="{ 'selected-card': pattern.id === selectedId }"
            @click="emits('activate', pattern.id)"
          >
            <q-item-section avatar>
              <q-avatar rounded size="40px">
                <q-icon name="picture_as_pdf" size="20px" />
              </q-avatar>
            </q-item-section>
            <q-item-section>
              <q-item-label>{{ pattern.name || '—' }}</q-item-label>
              <q-item-label caption>{{ pattern.designer }}</q-item-label>
            </q-item-section>
          </q-item>
        </q-list>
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

import { computed, onBeforeMount, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { usePatternStore } from 'src/stores/patternStore';
import { applySettings, settingsState, useSettingsStore } from 'src/stores/settingsStore';
import type { ViewMode } from 'src/stores/settingsStore';
import { saveSettings } from 'src/utils/settings';
import { moveCardFocus } from 'src/utils/shortcuts';
import LoadingOverlay from '../generic/LoadingOverlay.vue';
import PatternCard from './PatternCard.vue';

const { t } = useI18n();
const patternStore = usePatternStore();
const settings = useSettingsStore();

defineProps<{ selectedId?: number | null; splitView?: boolean }>();
const emits = defineEmits<{ activate: [id: number] }>();

/** Fokus-Navigation zwischen den Karten mit ↑/↓ (DOM-Reihenfolge). */
const listRoot = ref<HTMLElement | null>(null);
const onListKeydown = (event: KeyboardEvent) => moveCardFocus(event, listRoot.value);

/** Ansicht-Umschalter: liest/schreibt die gemerkte Einstellung und persistiert sie. */
const view = computed<ViewMode>({
  get: () => settings.patternView,
  set: (mode) => {
    applySettings({ patternView: mode });
    void saveSettings({ ...settingsState });
  },
});

const viewOptions = computed(() => [
  { value: 'grid', icon: 'grid_view', label: t('list.view.grid') },
  { value: 'list', icon: 'view_list', label: t('list.view.list') },
]);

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
/* Ausgewählte Listenzeile: gleiche Markierung wie die Karte, zeilentauglich. */
.selected-card {
  border-left: 3px solid var(--it-nav-active-text);
  box-shadow: var(--it-focus-ring);
}
</style>
