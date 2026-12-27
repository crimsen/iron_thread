<template>
  <q-page class="column page-content">
    <ProjectsList />
    <q-dialog v-model="showAddProjectDialog">
      <GenericInputs
        v-model="fab"
        :schema="schema"
        :loading="projectStore.isLoading"
        :loading-label="t('common.saving')"
        @save="save"
        @cancel="cancel"
        :title="t('projects.new')"
      />
    </q-dialog>
    <q-page-sticky position="bottom-right" :offset="[18, 18]">
      <q-btn
        class="glass-bg-primary fab-glass"
        fab
        icon="add"
        :aria-label="t('projects.new')"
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
import { useI18n } from 'vue-i18n';
import { Project } from 'src/types/extendenProject';
import { useProjectStore } from 'src/stores/projectStore';

const { t } = useI18n();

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

const save = async (project: Project) => {
  projectStore.isLoading = true;
  // Photo files are streamed to disk by GenericInputs before emitting save.
  await emitSave(project, undefined, showAddProjectDialog);
};

const cancel = () => {
  emitCancel(undefined, showAddProjectDialog);
};
</script>
