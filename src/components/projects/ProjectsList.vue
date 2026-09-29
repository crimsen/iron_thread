<template>
  <!--
    ProjectsList.vue
    Zeigt alle Projekte als Karten an. Zeigt während des initialen
    Ladens (isLoading) eine Lade-Überlagerung (LoadingOverlay) an.
  -->
  <!-- Lade-Animation beim initialen Laden der Projekte -->
  <LoadingOverlay
    :loading="projectStore.isLoading && projectStore.projects.length === 0"
    label="Projekte werden geladen…"
  />

  <!-- <q-list bordered seperator> -->
  <!--   <ProjectsListItem -->
  <!--     v-for="(project, index) in projectStore.projects" -->
  <!--     :key="`project-${index}`" -->
  <!--     :project="project" -->
  <!--   /> -->
  <!-- </q-list> -->
  <div
    class="row q-gutter-xs justify-center"
    v-for="(project, index) in projectStore.projects"
    :key="`project-${index}`"
  >
    <div class="col">
      <ProjectCard :project="project" />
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
// import ProjectsListItem from './ProjectsListItem.vue';
import ProjectCard from './ProjectCard.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import { onBeforeMount } from 'vue';

const projectStore = useProjectStore();

onBeforeMount(async () => {
  await projectStore.loadProjects();
});
</script>
