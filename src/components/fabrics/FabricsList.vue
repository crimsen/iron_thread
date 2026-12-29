<template>
  <!--
    FabricsList.vue
    Zeigt alle sichtbaren Stoffe als Karten im Raster. Zusätzlich ein Umschalter,
    der den „Papierkorb" (ausgeblendete, weil noch verwendete Stoffe) zeigt und
    das Wiederherstellen erlaubt.
  -->
  <div
    ref="listRoot"
    class="column"
    style="position: relative; min-height: 200px"
    @keydown="onListKeydown"
  >
    <LoadingOverlay
      :loading="fabricStore.isLoading && fabricStore.fabrics.length === 0"
      :label="t('fabrics.loading')"
      :absolute="true"
    />

    <div
      v-if="!fabricStore.isLoading || fabricStore.fabrics.length > 0"
      class="column folder-list-content"
      :class="{ 'folders-enabled': settings.foldersEnabled }"
    >
      <FolderNavigation
        v-if="settings.foldersEnabled"
        v-model="currentFolderId"
        scope="fabric"
        :enabled="true"
      />
      <ListToolbar
        v-model="search"
        :filters-enabled="settings.foldersEnabled"
        :active-filter-count="Number(settings.foldersEnabled && !currentFolderId && onlyUnfiled)"
      >
        <template #filters>
          <q-checkbox
            v-if="settings.foldersEnabled"
            v-model="onlyUnfiled"
            :disable="!!currentFolderId"
            :label="t('folders.onlyUnfiled')"
          />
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
        <template #trash>
          <q-btn
            flat
            dense
            no-caps
            :icon="showHidden ? 'visibility_off' : 'delete_sweep'"
            :label="showHidden ? t('fabrics.hideHidden') : t('fabrics.showHidden')"
            @click="toggleHidden"
          />
        </template>
      </ListToolbar>
      <div
        v-if="settings.foldersEnabled && !currentFolderId && onlyUnfiled"
        class="row q-px-sm q-pb-sm"
      >
        <q-chip dense removable class="glass-bg-primary" @remove="onlyUnfiled = false">{{
          t('folders.onlyUnfiled')
        }}</q-chip>
      </div>

      <!-- Papierkorb: ausgeblendete Stoffe, die noch in Projekten verwendet werden -->
      <div v-if="showHidden" class="q-px-sm q-pb-sm">
        <div class="text-subtitle2 text-weight-bold q-mb-xs">{{ t('fabrics.trash') }}</div>
        <p class="text-caption text-muted q-mb-sm">{{ t('fabrics.trashHint') }}</p>
        <q-list v-if="fabricStore.hiddenFabrics.length > 0" class="glass border-radius-all">
          <q-item v-for="fab in fabricStore.hiddenFabrics" :key="'hf-' + fab.id">
            <q-item-section avatar>
              <q-avatar rounded size="40px">
                <q-img v-if="thumb(fab)" :src="thumb(fab)" fit="cover" />
                <q-icon v-else name="inventory_2" size="20px" />
              </q-avatar>
            </q-item-section>
            <q-item-section>
              <q-item-label>{{ fab.name || '—' }}</q-item-label>
              <q-item-label caption>{{
                formatLength(fab.length, settings.lengthUnit)
              }}</q-item-label>
            </q-item-section>
            <q-item-section side>
              <q-btn
                flat
                dense
                no-caps
                color="primary"
                icon="restore_from_trash"
                :label="t('fabrics.restore')"
                @click="restore(fab)"
              />
            </q-item-section>
          </q-item>
        </q-list>
        <div v-else class="text-caption text-muted q-pa-md">{{ t('fabrics.trashEmpty') }}</div>
      </div>

      <!-- Leerzustand -->
      <div v-if="fabricStore.fabrics.length === 0" class="empty-state text-center q-pa-xl">
        <q-icon name="inventory_2" size="3.5rem" color="grey-5" />
        <div class="empty-title q-mt-md">{{ t('fabrics.empty') }}</div>
        <div class="text-muted q-mt-xs">{{ t('fabrics.emptyHint') }}</div>
      </div>
      <div v-else-if="filteredFabrics.length === 0" class="empty-state text-center q-pa-xl">
        <div class="text-muted">{{ t('list.noResults') }}</div>
      </div>

      <!-- Stoff-Karten im Raster. `card-grid` (auto-fill) hält die Karten lesbar,
           auch wenn Ordner-Baum und Drawer Platz nehmen. -->
      <div v-else-if="settings.fabricView === 'grid'" class="card-grid q-pa-sm">
        <div v-for="fabric in filteredFabrics" :key="fabric.id ?? `fabric-${fabric.name}`">
          <FabricCard
            :fabric="fabric"
            :selected="fabric.id === selectedId"
            @activate="emits('activate', $event)"
          />
        </div>
      </div>

      <!-- Kompakte Liste (Ansicht „Liste"): gleiche Aktivierung/Auswahl wie die Karte. -->
      <div v-else class="q-pa-sm">
        <q-list class="glass border-radius-all">
          <q-item
            v-for="fabric in filteredFabrics"
            :key="fabric.id ?? `fabric-${fabric.name}`"
            clickable
            v-ripple
            tabindex="0"
            role="button"
            data-focusable-card
            :class="{ 'selected-card': fabric.id === selectedId }"
            @click="emits('activate', fabric.id)"
          >
            <q-item-section avatar>
              <q-avatar rounded size="40px">
                <q-img v-if="thumb(fabric)" :src="thumb(fabric)" fit="cover" />
                <q-icon v-else name="inventory_2" size="20px" />
              </q-avatar>
            </q-item-section>
            <q-item-section>
              <q-item-label>{{ fabric.name || '—' }}</q-item-label>
              <q-item-label caption>{{ fabricMeta(fabric) }}</q-item-label>
              <FolderPath
                scope="fabric"
                :folder-id="fabric.folderId"
                :enabled="settings.foldersEnabled"
              />
            </q-item-section>
            <q-item-section side>
              <FolderMoveAction
                scope="fabric"
                :id="fabric.id"
                :name="fabric.name || '—'"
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
 * @file FabricsList.vue
 *
 * Listet alle sichtbaren Stoffe als Karten auf und bietet einen Papierkorb für
 * ausgeblendete Stoffe (mit Wiederherstellen). Nutzt den `fabricStore`.
 */
import { useFabricStore } from 'src/stores/fabricStore';
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';
import { useFabricXProject } from 'src/stores/fabricXProject';
import { applySettings, settingsState, useSettingsStore } from 'src/stores/settingsStore';
import type { ViewMode } from 'src/stores/settingsStore';
import { saveSettings } from 'src/utils/settings';
import FabricCard from './FabricCard.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import ListToolbar from 'src/components/generic/ListToolbar.vue';
import { computed, onBeforeMount, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import { formatLength } from 'src/utils';
import { kindOfFabricName } from '../kindOfFabric/models';
import type { Fabric } from 'src/types/extendedFabric';
import { moveCardFocus } from 'src/utils/shortcuts';
import FolderNavigation from 'src/components/folders/FolderNavigation.vue';
import FolderMoveAction from 'src/components/folders/FolderMoveAction.vue';
import FolderPath from 'src/components/folders/FolderPath.vue';
import { useListFilters } from 'src/composables/useListFilters';

const { t } = useI18n();
const fabricStore = useFabricStore();
const kindOfFabricStore = useKindOfFabricStore();
const fabricXProjectStore = useFabricXProject();
const settings = useSettingsStore();
const { search, onlyUnfiled } = useListFilters('fabric');
const currentFolderId = ref<string | null>(null);
const filteredFabrics = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  return fabricStore.fabrics.filter(
    (fabric) =>
      (!settings.foldersEnabled || (fabric.folderId ?? null) === currentFolderId.value) &&
      (!settings.foldersEnabled ||
        !!currentFolderId.value ||
        !onlyUnfiled.value ||
        (fabric.folderId ?? null) === null) &&
      [
        fabric.name,
        fabric.producer,
        fabric.length?.toString(),
        fabric.width?.toString(),
        fabric.costs?.toString(),
        fabric.totalCosts?.toString(),
        fabric.dateOfPurchase,
      ].some((value) => value?.toLocaleLowerCase().includes(query)),
  );
});

defineProps<{ selectedId?: string | null }>();
const emits = defineEmits<{ activate: [id: string] }>();

/** Fokus-Navigation zwischen den Karten mit ↑/↓ (DOM-Reihenfolge). */
const listRoot = ref<HTMLElement | null>(null);
const onListKeydown = (event: KeyboardEvent) => moveCardFocus(event, listRoot.value);

/** Ansicht-Umschalter: liest/schreibt die gemerkte Einstellung und persistiert sie. */
const view = computed<ViewMode>({
  get: () => settings.fabricView,
  set: (mode) => {
    applySettings({ fabricView: mode });
    void saveSettings({ ...settingsState });
  },
});

const viewOptions = computed(() => [
  { value: 'grid', icon: 'grid_view', label: t('list.view.grid') },
  { value: 'list', icon: 'view_list', label: t('list.view.list') },
]);

/** Metazeile der Listenzeile: Stoffart · Länge. */
const fabricMeta = (fabric: Fabric): string => {
  const kind = kindOfFabricStore.getKindOfFabricById(fabric.kindOfFabricId || '');
  const parts = [
    kind ? kindOfFabricName(kind, t) : '',
    formatLength(fabric.length, settings.lengthUnit),
  ];
  return parts.filter(Boolean).join(' · ');
};

/** Whether the "trash" (hidden fabrics) is shown. */
const showHidden = ref(false);

/** Thumbnail source for a fabric (preview preferred, original as fallback). */
const thumb = (fabric: Fabric): string | undefined => {
  const path = fabric.fotoPreviewPath ?? fabric.fotoPath;
  return path ? convertFileSrc(path) : undefined;
};

const toggleHidden = async () => {
  showHidden.value = !showHidden.value;
  // Refresh (and purge hidden+unused) when opening the trash.
  if (showHidden.value) await fabricStore.loadFabrics(true);
};

const restore = async (fabric: Fabric) => {
  await fabricStore.restoreFabric(fabric);
};

onBeforeMount(async () => {
  // Load related data once here (not per card) so the list shows without extra requests.
  await Promise.all([
    fabricStore.loadFabrics(),
    kindOfFabricStore.loadKindOfFabrics(),
    fabricXProjectStore.loadingFabricXProject(),
  ]);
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
