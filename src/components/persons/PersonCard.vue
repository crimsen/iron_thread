<template>
  <q-card
    class="glass person-card"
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
      </div></q-card-section
    ></q-card
  >
</template>
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import type { Person } from 'src/types/extendedPerson';
import { formatCentimeters } from './measurements';
const props = defineProps<{ person: Person; selected?: boolean }>();
defineEmits<{ activate: [id: string] }>();
const { t, locale } = useI18n();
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
  transition:
    background-color 0.15s,
    border-color 0.15s;
}
.person-card:focus-visible {
  outline: 2px solid var(--q-primary);
  outline-offset: 2px;
}
</style>
