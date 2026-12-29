<template>
  <q-card
    class="glass border-radius-all person-card"
    :class="{ 'selected-card': selected }"
    tabindex="0"
    role="button"
    data-focusable-card
    @click="$emit('activate', person.id)"
    @keydown.enter.self="$emit('activate', person.id)"
    @keydown.space.self.prevent="$emit('activate', person.id)"
    ><q-card-section class="row items-center no-wrap q-gutter-md"
      ><q-avatar rounded size="64px"
        ><q-img v-if="photo" :src="photo" fit="cover" /><q-icon v-else name="person" size="28px"
      /></q-avatar>
      <div class="col">
        <div class="text-subtitle1">{{ person.name || t('persons.unnamed') }}</div>
        <div class="text-caption text-muted">{{ summary }}</div>
        <div class="row items-center">
          <FolderPath
            scope="person"
            :folder-id="person.folderId"
            :enabled="settings.foldersEnabled"
          />
        </div></div
    ></q-card-section>
    <!-- Fußzeile: Verschieben-Button rechts unten. -->
    <div v-if="settings.foldersEnabled" class="row items-center justify-end q-pa-xs">
      <FolderMoveAction
        scope="person"
        :id="person.id"
        :name="person.name || '—'"
        :enabled="settings.foldersEnabled"
      />
    </div>
  </q-card>
</template>
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import type { Person } from 'src/types/extendedPerson';
import { formatCentimeters } from './measurements';
import { useSettingsStore } from 'src/stores/settingsStore';
import FolderPath from 'src/components/folders/FolderPath.vue';
import FolderMoveAction from 'src/components/folders/FolderMoveAction.vue';
const props = defineProps<{ person: Person; selected?: boolean }>();
defineEmits<{ activate: [id: string] }>();
const { t, locale } = useI18n();
const settings = useSettingsStore();
const photo = computed(() =>
  props.person.fotoPreviewPath || props.person.fotoPath
    ? convertFileSrc(props.person.fotoPreviewPath || props.person.fotoPath!)
    : undefined,
);
const summary = computed(
  () =>
    ['height', 'bust']
      .filter((k) => props.person.measurements?.[k as 'height' | 'bust'] != null)
      .map(
        (k) =>
          `${t(`measurements.labels.${k}`)} ${formatCentimeters(props.person.measurements?.[k as 'height' | 'bust'], locale.value)}`,
      )
      .join(' · ') || t('persons.summaryEmpty'),
);
</script>
<style scoped>
.person-card {
  height: 100%;
  cursor: pointer;
  /* Flex-Spalte: die Fußzeile bleibt unten, auch wenn die Karte gestreckt wird. */
  display: flex;
  flex-direction: column;
  transition:
    background-color 0.15s,
    border-color 0.15s;
}
.person-card > .q-card__section {
  flex: 1 1 auto;
}
.person-card:focus-visible {
  outline: 2px solid var(--q-primary);
  outline-offset: 2px;
}
</style>
