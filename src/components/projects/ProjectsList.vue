<template>
  <!--
    ProjectsList.vue
    Zeigt alle Projekte als Karten im Raster an. Zeigt während des initialen
    Ladens ein LoadingOverlay und bei leerem Bestand einen Empty-State.
  -->
  <div class="column" style="position: relative; min-height: 200px">
    <LoadingOverlay
      :loading="projectStore.isLoading && projectStore.projects.length === 0"
      :label="t('projects.loading')"
      :absolute="true"
    />

    <div v-if="!projectStore.isLoading || projectStore.projects.length > 0" class="column">
      <!-- Leerzustand -->
      <div v-if="projectStore.projects.length === 0" class="empty-state text-center q-pa-xl">
        <q-icon name="folder_open" size="3.5rem" color="grey-5" />
        <div class="empty-title q-mt-md">{{ t('projects.empty') }}</div>
        <div class="text-muted q-mt-xs">{{ t('projects.emptyHint') }}</div>
      </div>

      <!-- Projekt-Karten im Raster -->
      <div v-else class="row q-col-gutter-sm q-pa-sm">
        <div
          v-for="(project, index) in projectStore.projects"
          :key="`project-${index}`"
          class="col-xs-12 col-sm-6 col-md-4 col-lg-3"
        >
          <ProjectCard :project="project" />
        </div>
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
import { onBeforeMount } from 'vue';
import { useI18n } from 'vue-i18n';

const { t } = useI18n();
const projectStore = useProjectStore();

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
.text-muted {
  color: var(--it-text-muted);
}
</style>
