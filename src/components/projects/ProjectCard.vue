<template>
  <q-card
    class="glass q-ma-sm border-radius-all"
    v-ripple
    @click="openProject"
    style="position: relative"
  >
    <!-- Loading-Overlay während des Löschvorgangs -->
    <LoadingOverlay
      :loading="projectStore.isLoading && isDeleting"
      label="Projekt wird gelöscht …"
      :absolute="true"
    />

    <q-card-section horizontal>
      <div class="col-auto">
        <!-- Gallery of all photos as thumbnails -->
        <div class="row q-gutter-xs q-pa-xs" style="max-width: 160px" v-if="allPhotos.length > 0">
          <q-img
            v-for="(path, index) in allPhotos"
            :key="index"
            class="thumpnail border-radius-all cursor-pointer"
            :src="convertFileSrc(path)"
            style="width: 60px; height: 60px; object-fit: cover"
          />
        </div>
        <q-img
          v-else
          class="thumpnail border-radius-left"
          src="/upload_fabric.png"
        />
      </div>

      <div class="col">
        <div class="row full-width justify-center">
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="project.name" label="Name" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="project.size" label="Size" />
          </div>
        </div>
        <div class="row q-px-sm q-py-xs" v-if="project.totalCosts != null">
          <q-input readonly :modelValue="`${project.totalCosts.toFixed(2)} \u20AC`" label="Total Costs" />
        </div>
        <div class="row q-px-sm q-py-xs" v-if="project.patterns?.length > 0">
          <q-chip size="sm" color="secondary" text-color="white">{{ project.patterns.length }} Pattern(s)</q-chip>
        </div>
        <div class="row q-px-sm q-py-xs" v-if="(project.fotoPaths?.length ?? 0) > 1">
          <q-chip size="sm" color="accent" text-color="white">{{ project.fotoPaths.length }} Foto(s)</q-chip>
        </div>
      </div>
    </q-card-section>
  </q-card>

  <!-- Bearbeiten-Dialog -->
  <q-dialog v-model="showDialog" v-if="modifyProject">
    <GenericInputs
      v-model="modifyProject"
      :schema="schema"
      :loading="projectStore.isLoading"
      @save="save"
      @cancel="cancel"
      @delete="requestDelete"
      deletable
    />
  </q-dialog>

  <!-- Bestätigungsdialog vor dem endgültigen Löschen -->
  <q-dialog v-model="showConfirmDelete" persistent>
    <q-card class="glass border-radius-all">
      <q-card-section class="row items-center q-gutter-md">
        <q-icon name="warning" color="negative" size="3rem" />
        <div class="text-h6">Projekt wirklich löschen?</div>
      </q-card-section>
      <q-card-section class="q-pt-none">
        <p>
          Das Projekt <strong>{{ modifyProject?.name || 'unbekannt' }}</strong>
          und alle zugehörigen Fotos werden endgültig gelöscht.
        </p>
        <p class="text-caption text-grey">
          Verknüpfte Stoffe und Schnittmuster bleiben erhalten.
        </p>
      </q-card-section>
      <q-card-actions align="right">
        <q-btn
          flat
          label="Abbrechen"
          color="primary"
          @click="showConfirmDelete = false"
        />
        <q-btn
          flat
          label="Löschen"
          color="negative"
          @click="confirmDelete"
        />
      </q-card-actions>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
import { useProjectStore } from 'src/stores/projectStore';
import type { Project } from 'src/types/extendenProject';
import { computed, ref } from 'vue';
import { convertFileSrc } from '@tauri-apps/api/core';
import GenericInputs from '../generic/GenericInputs.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import { schema, emitCancel, emitSave, emitDelete } from './models';
import { toBase64 } from 'src/utils';
import { info } from '@tauri-apps/plugin-log';

const props = defineProps<{ project: Project }>();

/**
 * Steuert die Sichtbarkeit des Bearbeiten-Dialogs.
 */
const showDialog = ref(false);

/**
 * Steuert die Sichtbarkeit des Lösch-Bestätigungsdialogs.
 */
const showConfirmDelete = ref(false);

/**
 * Flag, ob gerade ein Löschvorgang läuft.
 * Wird verwendet, um das LoadingOverlay spezifisch für den Löschvorgang
 * anzuzeigen (unterscheidbar vom Speicher-Ladezustand).
 */
const isDeleting = ref(false);

/**
 * Kopie des aktuell bearbeiteten Projekts (Deep Copy).
 */
const modifyProject = ref<Project>();

/**
 * Öffnet den Bearbeiten-Dialog.
 * Erzeugt eine tiefe Kopie des Projekts, um das Original nicht zu mutieren.
 */
const openProject = () => {
  // Create a deep copy to avoid mutating the original project
  modifyProject.value = JSON.parse(JSON.stringify(props.project));
  showDialog.value = true;
};

/** All photo paths to display, limited to a reasonable preview count (up to 3). */
const allPhotos = computed(() => {
  const paths = props.project.fotoPaths;
  if (paths && paths.length > 0) {
    return paths.slice(0, 3);
  }
  return [];
});

/**
 * Save handler: converts pending file data to base64 and persists.
 * Supports both single photo (legacy fabric-style) and multiple photos.
 *
 * Sets `projectStore.isLoading = true` BEFORE base64 conversion so the
 * LoadingOverlay in GenericInputs covers both the conversion AND the
 * subsequent backend save_project call.
 *
 * When saving a project with multiple photos:
 * - Existing photos are kept via `fotoPaths` (list of paths)
 * - New photos are uploaded via `fileData` (array of base64 strings)
 * - Photos removed by user are already filtered out of `fotoPaths`
 */
const projectStore = useProjectStore();
const save = async (project: Project, file: File | undefined = undefined) => {
  // Activate loading overlay before the potentially slow base64 conversion
  projectStore.isLoading = true;
  // Handle single file upload (fotoPath) - legacy support for fabric-style single photo
  if (file) {
    const full_base64 = await toBase64(file);
    project.fileData = [full_base64.split(',')[1] as string];
  }

  // Convert new multiple photos if any are pending
  // GenericMultiPhoto manages new photos via fileData field already set on modelCopy
  // The parent store handles the rest via projectApi.save()

  await emitSave(project, undefined, showDialog);
  await info('click save');
};

const cancel = () => {
  emitCancel(modifyProject, showDialog);
};

/**
 * Wird aufgerufen, wenn der Benutzer im GenericInputs auf "Delete" klickt.
 * Öffnet den Bestätigungsdialog.
 */
const requestDelete = () => {
  showConfirmDelete.value = true;
};

/**
 * Bestätigt das Löschen des Projekts.
 * Ruft emitDelete auf, das den Store deleteProject aufruft,
 * und schließt danach beide Dialoge.
 */
const confirmDelete = async () => {
  if (!modifyProject.value) return;
  isDeleting.value = true;
  await emitDelete(modifyProject.value, showDialog);
  showConfirmDelete.value = false;
  isDeleting.value = false;
};
</script>
<style lang="scss" scoped></style>
