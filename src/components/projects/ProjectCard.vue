<template>
  <q-card
    class="glass q-ma-sm border-radius-all card-fill"
    v-ripple
    @click="openProject"
    style="position: relative"
  >
    <LoadingOverlay
      :loading="projectStore.isLoading && isDeleting"
      :label="t('common.deleting')"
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
        <q-img v-else class="thumpnail border-radius-left" src="/upload_fabric.png" />
      </div>

      <div class="col">
        <div class="row full-width justify-center">
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="project.name" :label="t('fields.name')" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="project.size" :label="t('fields.size')" />
          </div>
        </div>
        <div class="row q-px-sm q-py-xs" v-if="project.totalCosts != null">
          <q-input
            readonly
            :modelValue="formatCurrency(project.totalCosts, settings.currency, settings.locale)"
            :label="t('fields.totalCosts')"
          />
        </div>
        <div class="row q-px-sm q-py-xs" v-if="project.patterns?.length > 0">
          <q-chip size="sm" color="secondary" text-color="white">
            {{ t('projects.patterns', { count: project.patterns.length }) }}
          </q-chip>
        </div>
        <div class="row q-px-sm q-py-xs" v-if="(project.fotoPaths?.length ?? 0) > 1">
          <q-chip size="sm" color="accent" text-color="white">
            {{ t('projects.photos', { count: project.fotoPaths.length }) }}
          </q-chip>
        </div>
      </div>
    </q-card-section>
  </q-card>

  <!-- Übersicht / Bearbeiten-Dialog -->
  <q-dialog v-model="showDialog" v-if="modifyProject">
    <GenericInputs
      v-model="modifyProject"
      :schema="schema"
      :readonly="mode === 'view'"
      :loading="projectStore.isLoading"
      :loading-label="t('common.saving')"
      @save="save"
      @cancel="cancel"
      @delete="requestDelete"
      @edit="mode = 'edit'"
      deletable
    />
  </q-dialog>

  <!-- Bestätigungsdialog vor dem endgültigen Löschen -->
  <q-dialog v-model="showConfirmDelete" persistent>
    <q-card class="glass border-radius-all">
      <q-card-section class="row items-center q-gutter-md">
        <q-icon name="warning" color="negative" size="3rem" />
        <div class="text-h6">{{ t('projects.deleteConfirmTitle') }}</div>
      </q-card-section>
      <q-card-section class="q-pt-none">
        <p>
          {{
            t('projects.deleteConfirmBody', { name: modifyProject?.name || t('projects.unknown') })
          }}
        </p>
        <p class="text-caption text-muted">{{ t('projects.deleteConfirmNote') }}</p>
      </q-card-section>
      <q-card-actions align="right">
        <q-btn
          flat
          :label="t('common.cancel')"
          color="primary"
          @click="showConfirmDelete = false"
        />
        <q-btn flat :label="t('common.delete')" color="negative" @click="confirmDelete" />
      </q-card-actions>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
import { useProjectStore } from 'src/stores/projectStore';
import type { Project } from 'src/types/extendenProject';
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import GenericInputs from '../generic/GenericInputs.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import { schema, emitCancel, emitSave, emitDelete } from './models';
import { useSettingsStore } from 'src/stores/settingsStore';
import { formatCurrency } from 'src/utils';

const { t } = useI18n();
const settings = useSettingsStore();

const props = defineProps<{ project: Project }>();

/** Steuert die Sichtbarkeit des Bearbeiten-Dialogs. */
const showDialog = ref(false);

/** Steuert die Sichtbarkeit des Lösch-Bestätigungsdialogs. */
const showConfirmDelete = ref(false);

/** Flag, ob gerade ein Löschvorgang läuft. */
const isDeleting = ref(false);

/** Kopie des aktuell bearbeiteten Projekts (Deep Copy). */
const modifyProject = ref<Project>();

/** Dialogstufe: `view` = schreibgeschützte Übersicht, `edit` = Formular. */
const mode = ref<'view' | 'edit'>('view');

/**
 * Öffnet den Dialog mit einer Deep Copy – zunächst als schreibgeschützte
 * Übersicht; „Bearbeiten“ wechselt in den Editier-Modus. Die Deep Copy
 * verhindert, dass Änderungen am Original vorgenommen werden.
 */
const openProject = () => {
  modifyProject.value = JSON.parse(JSON.stringify(props.project));
  mode.value = 'view';
  showDialog.value = true;
};

/** All display photo paths (previews when available), limited to 3. */
const allPhotos = computed(() => {
  const previews = props.project.fotoPreviewPaths;
  const paths = previews && previews.length > 0 ? previews : props.project.fotoPaths;
  return paths && paths.length > 0 ? paths.slice(0, 3) : [];
});

const projectStore = useProjectStore();

/**
 * Save handler: converts pending file data to base64 and persists.
 */
const save = async (project: Project) => {
  projectStore.isLoading = true;
  // New photos are streamed to disk by GenericInputs before emitting save.
  await emitSave(project, undefined, showDialog);
};

const cancel = () => {
  emitCancel(modifyProject, showDialog);
};

/** Wird aufgerufen, wenn der Benutzer auf "Löschen" klickt. */
const requestDelete = () => {
  showConfirmDelete.value = true;
};

/** Bestätigt das Löschen des Projekts. */
const confirmDelete = async () => {
  if (!modifyProject.value) return;
  isDeleting.value = true;
  await emitDelete(modifyProject.value, showDialog);
  showConfirmDelete.value = false;
  isDeleting.value = false;
};
</script>
<style lang="scss" scoped>
.card-fill {
  height: 100%;
}
.text-muted {
  color: var(--it-text-muted);
}
</style>
