<!--
ProjectCard.vue - Card component for displaying a project.

Shows project details. A click (or Enter/Space) reports the project via
`activate` to the page, which owns selection, dialog and the delete confirmation.
-->
<template>
  <q-card
    class="glass q-ma-sm border-radius-all card-fill"
    :class="{ 'selected-card': selected }"
    v-ripple
    tabindex="0"
    role="button"
    data-focusable-card
    @click="activate"
    @keydown.enter.self="activate"
    @keydown.space.self.prevent="activate"
    style="position: relative"
  >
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
          <div class="col-12 q-px-sm q-py-xs row items-center">
            <FolderPath
              scope="project"
              :folder-id="project.folderId"
              :enabled="settings.foldersEnabled"
            />
          </div>
        </div>
        <div class="project-card-fields">
          <div class="q-px-sm q-py-xs">
            <q-input readonly :modelValue="project.name" :label="t('fields.name')" />
          </div>
          <div class="q-px-sm q-py-xs">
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
    <!-- Fußzeile: Verschieben-Button rechts unten. -->
    <div v-if="settings.foldersEnabled" class="row items-center justify-end q-pa-xs">
      <FolderMoveAction
        scope="project"
        :id="project.id"
        :name="project.name"
        :enabled="settings.foldersEnabled"
      />
    </div>
  </q-card>
</template>

<script setup lang="ts">
/**
 * @file ProjectCard.vue
 *
 * Karten-Komponente für ein einzelnes Projekt. Meldet per `activate` die
 * Projekt-ID an die Seite; Auswahl, Dialog und Löschbestätigung liegen in
 * ProjectPage.vue.
 */
import type { Project } from 'src/types/extendenProject';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import { useSettingsStore } from 'src/stores/settingsStore';
import { formatCurrency } from 'src/utils';
import FolderPath from 'src/components/folders/FolderPath.vue';
import FolderMoveAction from 'src/components/folders/FolderMoveAction.vue';

const { t } = useI18n();
const settings = useSettingsStore();

const props = defineProps<{ project: Project; readonly?: boolean; selected?: boolean }>();
const emits = defineEmits<{ activate: [id: string] }>();

/** Meldet das Projekt an die Seite. Im `readonly`-Modus bleibt die Karte passiv. */
const activate = () => {
  if (props.readonly) return;
  emits('activate', props.project.id);
};

/** All display photo paths (previews when available), limited to 3. */
const allPhotos = computed(() => {
  const previews = props.project.fotoPreviewPaths;
  const paths = previews && previews.length > 0 ? previews : props.project.fotoPaths;
  return paths && paths.length > 0 ? paths.slice(0, 3) : [];
});
</script>
<style lang="scss" scoped>
.card-fill {
  height: 100%;
  // Flex-Spalte: die Fußzeile bleibt unten, auch wenn die Karte gestreckt wird.
  display: flex;
  flex-direction: column;
}
.card-fill > .q-card__section {
  flex: 1 1 auto;
}
// Adaptives Feld-Gitter: eine Spalte bei schmaler Karte, sonst zwei.
.project-card-fields {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(130px, 1fr));
}
.project-card-fields > * {
  min-width: 0;
}
// Ausgewählte Karte: Haarlinie + Fokusring (nicht nur Farbe).
.selected-card {
  border: 2px solid var(--it-nav-active-text) !important;
  box-shadow: var(--it-focus-ring);
}
</style>
