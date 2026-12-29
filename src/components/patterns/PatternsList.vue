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

    <div
      v-if="!patternStore.isLoading || patternStore.patterns.length > 0"
      class="column folder-list-content"
      :class="{ 'folders-enabled': settings.foldersEnabled }"
    >
      <FolderNavigation
        v-if="settings.foldersEnabled"
        v-model="currentFolderId"
        scope="pattern"
        :enabled="true"
      />
      <ListToolbar
        v-model="search"
        :filters-enabled="true"
        :active-filter-count="activeFilterCount"
      >
        <template #filters>
          <div class="column q-gutter-sm">
            <q-checkbox
              v-if="settings.foldersEnabled"
              v-model="onlyUnfiled"
              :disable="!!currentFolderId"
              :label="t('folders.onlyUnfiled')"
            />
            <q-select
              v-for="axis in categoryAxes"
              :key="axis.id"
              v-model="categoryFilters[axis.id]"
              multiple
              use-chips
              clearable
              dense
              outlined
              emit-value
              map-options
              :options="categoryOptions(axis.id)"
              :label="t('categories.filterAxis', { axis: t(`categories.axes.${axis.id}`) })"
            />
          </div>
        </template>
        <template #view>
          <q-btn-toggle
            v-model="view"
            dense
            flat
            no-caps
            toggle-color="primary"
            :options="viewOptions"
            :aria-label="t('list.view.label')"
          />
        </template>
      </ListToolbar>
      <div v-if="activeFilters" class="row q-px-sm q-pb-sm q-gutter-xs">
        <q-chip
          v-if="settings.foldersEnabled && !currentFolderId && onlyUnfiled"
          dense
          removable
          class="glass-bg-primary"
          @remove="onlyUnfiled = false"
        >
          {{ t('folders.onlyUnfiled') }}
        </q-chip>
        <q-chip
          v-for="filter in activeCategoryFilters"
          :key="`${filter.axis}:${filter.value}`"
          dense
          removable
          class="glass-bg-primary"
          @remove="removeFilter(filter.axis, filter.value)"
        >
          {{ t(`categories.axes.${filter.axis}`) }} ·
          {{ categoryValueLabel(filter.axis, filter.value) }}
        </q-chip>
      </div>

      <!-- Leerzustand -->
      <div v-if="patternStore.patterns.length === 0" class="empty-state text-center q-pa-xl">
        <q-icon name="content_paste" size="3.5rem" color="grey-5" />
        <div class="empty-title q-mt-md">{{ t('patterns.empty') }}</div>
        <div class="text-muted q-mt-xs">{{ t('patterns.emptyHint') }}</div>
      </div>
      <div v-else-if="filteredPatterns.length === 0" class="empty-state text-center q-pa-xl">
        <div class="text-muted">{{ t('list.noResults') }}</div>
      </div>

      <!-- Pattern-Karten im Raster (`card-grid`, auto-fill). -->
      <div v-else-if="settings.patternView === 'grid'" class="card-grid q-pa-sm">
        <div v-for="pattern in filteredPatterns" :key="pattern.id">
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
            v-for="pattern in filteredPatterns"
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
              <FolderPath
                scope="pattern"
                :folder-id="pattern.folderId"
                :enabled="settings.foldersEnabled"
              />
            </q-item-section>
            <q-item-section side>
              <FolderMoveAction
                scope="pattern"
                :id="pattern.id"
                :name="pattern.name || '—'"
                :enabled="settings.foldersEnabled"
              />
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
import ListToolbar from '../generic/ListToolbar.vue';
import PatternCard from './PatternCard.vue';
import { specsToText } from './sizes';
import FolderNavigation from 'src/components/folders/FolderNavigation.vue';
import FolderMoveAction from 'src/components/folders/FolderMoveAction.vue';
import FolderPath from 'src/components/folders/FolderPath.vue';
import { categoryAxes } from './categories';
import { useListFilters } from 'src/composables/useListFilters';

const { t } = useI18n();
const patternStore = usePatternStore();
const settings = useSettingsStore();
const { search, onlyUnfiled, categories: categoryFilters } = useListFilters('pattern');
const currentFolderId = ref<string | null>(null);
const categoryOptions = (axis: string) => {
  const presets = categoryAxes.find((item) => item.id === axis)?.values ?? [];
  const values = [
    ...new Set([
      ...presets,
      ...patternStore.patterns.flatMap((pattern) =>
        pattern.categories.filter((tag) => tag.axis === axis).map((tag) => tag.value),
      ),
    ]),
  ];
  return values.map((value) => ({ label: categoryValueLabel(axis, value), value }));
};
const categoryValueLabel = (axis: string, value: string) =>
  categoryAxes.find((item) => item.id === axis)?.values.includes(value as never)
    ? t(`categories.values.${value}`)
    : value;
const activeCategoryFilters = computed(() =>
  Object.entries(categoryFilters).flatMap(([axis, values]) =>
    (values ?? []).map((value) => ({ axis, value })),
  ),
);
const activeFilters = computed(
  () =>
    activeCategoryFilters.value.length +
    Number(settings.foldersEnabled && !currentFolderId.value && onlyUnfiled.value),
);
const activeFilterCount = computed(() => activeFilters.value);
const removeFilter = (axis: string, value: string) => {
  categoryFilters[axis] = (categoryFilters[axis] ?? []).filter((item) => item !== value);
};
const filteredPatterns = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  return patternStore.patterns.filter((pattern) => {
    if (settings.foldersEnabled && (pattern.folderId ?? null) !== currentFolderId.value)
      return false;
    if (
      settings.foldersEnabled &&
      !currentFolderId.value &&
      onlyUnfiled.value &&
      (pattern.folderId ?? null) !== null
    )
      return false;
    const matchesCategories = Object.entries(categoryFilters).every(
      ([axis, values]) =>
        !values?.length ||
        pattern.categories.some((tag) => tag.axis === axis && values.includes(tag.value)),
    );
    if (!matchesCategories) return false;
    const fields: (string | null | undefined)[] = [
      pattern.name,
      pattern.designer,
      pattern.price?.toString(),
      specsToText(pattern.sizes),
      pattern.notes,
    ];
    return fields.some((value) => value?.toLocaleLowerCase().includes(query));
  });
});

defineProps<{ selectedId?: string | null }>();
const emits = defineEmits<{ activate: [id: string] }>();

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
/* Ausgewählte Listenzeile: gleiche Markierung wie die Karte, zeilentauglich. */
.selected-card {
  border-left: 3px solid var(--it-nav-active-text);
  box-shadow: var(--it-focus-ring);
}
</style>
