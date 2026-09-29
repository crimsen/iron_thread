<template>
  <q-page class="column">
    <ProjectsList />
    <q-dialog v-model="showAddProjectDialog">
      <GenericInputs
        v-model="fab"
        :schema="schema"
        :loading="projectStore.isLoading"
        @save="save"
        @cancel="cancel"
        title="New Project"
      />
    </q-dialog>
    <q-page-sticky position="bottom-right" :offset="[18, 18]">
      <q-btn
        class="glass-btn fab-glass glass-text"
        fab
        icon="add"
        @click="openAddProjectDialog"
      />
    </q-page-sticky>
  </q-page>
</template>

<script setup lang="ts">
import ProjectsList from 'src/components/projects/ProjectsList.vue';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import { emitCancel, emitSave, emptyProject, schema } from 'src/components/projects/models';
import { ref } from 'vue';
import { Project } from 'src/types/extendenProject';
import { toBase64 } from 'src/utils';
import { useProjectStore } from 'src/stores/projectStore';

const projectStore = useProjectStore();
const fab = ref({ ...emptyProject });

const showAddProjectDialog = ref<boolean>(false);

/**
 * Öffnet den Dialog zum Hinzufügen eines neuen Projekts.
 * Setzt das Formular auf leere Werte zurück (neue Objekt-Referenz),
 * damit alte Daten aus vorherigen Edit-Vorgängen nicht übernommen werden.
 */
const openAddProjectDialog = () => {
  fab.value = { ...emptyProject };
  showAddProjectDialog.value = true;
};

const save = async (project: Project, file: File | undefined = undefined) => {
  // Activate loading overlay before base64 conversion and backend save call
  projectStore.isLoading = true;
  if (file) {
    const fileData = await toBase64(file);
    project.fileData = [fileData.split(',')[1] as string];
  }
  await emitSave(project, file, showAddProjectDialog);
};

const cancel = () => {
  emitCancel(undefined, showAddProjectDialog);
};
</script>
