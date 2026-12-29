<template>
  <!--
    ProjectsList.vue
    Zeigt alle Projekte als Karten im Raster an. Zeigt während des initialen
    Ladens ein LoadingOverlay und bei leerem Bestand einen Empty-State.
  -->
  <div
    ref="listRoot"
    class="column"
    style="position: relative; min-height: 200px"
    @keydown="onListKeydown"
  >
    <LoadingOverlay
      :loading="projectStore.isLoading && projectStore.projects.length === 0"
      :label="t('projects.loading')"
      :absolute="true"
    />

    <div
      v-if="!projectStore.isLoading || projectStore.projects.length > 0"
      class="column folder-list-content"
      :class="{ 'folders-enabled': settings.foldersEnabled }"
    >
      <FolderNavigation
        v-if="settings.foldersEnabled"
        v-model="currentFolderId"
        scope="project"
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
      </ListToolbar>
      <div
        v-if="settings.foldersEnabled && !currentFolderId && onlyUnfiled"
        class="row q-px-sm q-pb-sm"
      >
        <q-chip dense removable class="glass-bg-primary" @remove="onlyUnfiled = false">{{
          t('folders.onlyUnfiled')
        }}</q-chip>
      </div>

      <!-- Leerzustand -->
      <div v-if="projectStore.projects.length === 0" class="empty-state text-center q-pa-xl">
        <q-icon name="folder_open" size="3.5rem" color="grey-5" />
        <div class="empty-title q-mt-md">{{ t('projects.empty') }}</div>
        <div class="text-muted q-mt-xs">{{ t('projects.emptyHint') }}</div>
      </div>
      <div v-else-if="filteredProjects.length === 0" class="empty-state text-center q-pa-xl">
        <div class="text-muted">{{ t('list.noResults') }}</div>
      </div>

      <!-- Projekt-Karten im Raster (`card-grid`, auto-fill). -->
      <div v-else-if="settings.projectView === 'grid'" class="card-grid q-pa-sm">
        <div v-for="project in filteredProjects" :key="project.id">
          <ProjectCard
            :project="project"
            :selected="project.id === selectedId"
            @activate="emits('activate', $event)"
          />
        </div>
      </div>

      <!-- Kompakte Liste (Ansicht „Liste"): gleiche Aktivierung/Auswahl wie die Karte. -->
      <div v-else class="q-pa-sm">
        <q-list class="glass border-radius-all">
          <q-item
            v-for="project in filteredProjects"
            :key="project.id"
            clickable
            v-ripple
            tabindex="0"
            role="button"
            data-focusable-card
            :class="{ 'selected-card': project.id === selectedId }"
            @click="emits('activate', project.id)"
          >
            <q-item-section avatar>
              <q-avatar rounded size="40px">
                <q-img v-if="thumb(project)" :src="thumb(project)" fit="cover" />
                <q-icon v-else name="folder_open" size="20px" />
              </q-avatar>
            </q-item-section>
            <q-item-section>
              <q-item-label>{{ project.name }}</q-item-label>
              <q-item-label caption>{{ project.size }}</q-item-label>
              <FolderPath
                scope="project"
                :folder-id="project.folderId"
                :enabled="settings.foldersEnabled"
              />
            </q-item-section>
            <q-item-section side>
              <FolderMoveAction
                scope="project"
                :id="project.id"
                :name="project.name"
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
 * @file ProjectsList.vue
 *
 * Listet alle Projekte aus dem Projekt-Store auf.
 * Zeigt eine Lade-Überlagerung (LoadingOverlay) während des
 * initialen Ladens, wenn noch keine Projekte vorhanden sind.
 */
import { useProjectStore } from 'src/stores/projectStore';
import ProjectCard from './ProjectCard.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import ListToolbar from 'src/components/generic/ListToolbar.vue';
import { computed, onBeforeMount, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import { applySettings, settingsState, useSettingsStore } from 'src/stores/settingsStore';
import type { ViewMode } from 'src/stores/settingsStore';
import { saveSettings } from 'src/utils/settings';
import { moveCardFocus } from 'src/utils/shortcuts';
import type { Project } from 'src/types/extendenProject';
import FolderNavigation from 'src/components/folders/FolderNavigation.vue';
import FolderMoveAction from 'src/components/folders/FolderMoveAction.vue';
import FolderPath from 'src/components/folders/FolderPath.vue';
import { useListFilters } from 'src/composables/useListFilters';

const { t } = useI18n();
const projectStore = useProjectStore();
const settings = useSettingsStore();
const { search, onlyUnfiled } = useListFilters('project');
const currentFolderId = ref<string | null>(null);
const filteredProjects = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  return projectStore.projects.filter(
    (project) =>
      (!settings.foldersEnabled || (project.folderId ?? null) === currentFolderId.value) &&
      (!settings.foldersEnabled ||
        !!currentFolderId.value ||
        !onlyUnfiled.value ||
        (project.folderId ?? null) === null) &&
      [project.name, project.size?.toString(), project.totalCosts?.toString(), project.notes].some(
        (value) => value?.toLocaleLowerCase().includes(query),
      ),
  );
});

defineProps<{ selectedId?: string | null }>();
const emits = defineEmits<{ activate: [id: string] }>();

/** Fokus-Navigation zwischen den Karten mit ↑/↓ (DOM-Reihenfolge). */
const listRoot = ref<HTMLElement | null>(null);
const onListKeydown = (event: KeyboardEvent) => moveCardFocus(event, listRoot.value);

/** Ansicht-Umschalter: liest/schreibt die gemerkte Einstellung und persistiert sie. */
const view = computed<ViewMode>({
  get: () => settings.projectView,
  set: (mode) => {
    applySettings({ projectView: mode });
    void saveSettings({ ...settingsState });
  },
});

const viewOptions = computed(() => [
  { value: 'grid', icon: 'grid_view', label: t('list.view.grid') },
  { value: 'list', icon: 'view_list', label: t('list.view.list') },
]);

/** Erstes Projektfoto (Vorschau bevorzugt) für die Listenzeile. */
const thumb = (project: Project): string | undefined => {
  const paths = project.fotoPreviewPaths?.length ? project.fotoPreviewPaths : project.fotoPaths;
  return paths && paths.length > 0 ? convertFileSrc(paths[0]!) : undefined;
};

onBeforeMount(async () => {
  await projectStore.loadProjects();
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
