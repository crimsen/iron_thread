<template>
  <div class="person-select column q-gutter-xs">
    <q-input
      v-if="readonly"
      readonly
      :model-value="selected ? selected.name || t('persons.unnamed') : t('common.notAvailable')"
      :label="label"
    >
      <template v-if="selected" #prepend>
        <q-avatar rounded size="32px" class="person-thumb">
          <q-img v-if="photoFor(selected)" :src="photoFor(selected)" fit="cover" />
          <q-icon v-else name="person" size="18px" />
        </q-avatar>
      </template>
    </q-input>
    <q-select
      v-else
      v-model="selection"
      :options="options"
      option-label="label"
      option-value="value"
      emit-value
      map-options
      clearable
      :label="label"
    >
      <template v-if="selected" #prepend>
        <q-avatar rounded size="32px" class="person-thumb">
          <q-img v-if="photoFor(selected)" :src="photoFor(selected)" fit="cover" />
          <q-icon v-else name="person" size="18px" />
        </q-avatar>
      </template>
      <template #option="scope">
        <q-item v-bind="scope.itemProps">
          <q-item-section avatar>
            <q-avatar rounded size="36px" class="person-thumb">
              <q-img
                v-if="photoFor(scope.opt.person)"
                :src="photoFor(scope.opt.person)"
                fit="cover"
              />
              <q-icon v-else name="person" size="20px" />
            </q-avatar>
          </q-item-section>
          <q-item-section>
            <q-item-label>{{ scope.opt.label }}</q-item-label>
          </q-item-section>
        </q-item>
      </template>
    </q-select>

    <div v-if="selected" class="row justify-end">
      <q-btn
        class="glass-btn glass-text border-radius-all"
        :label="t('persons.showMeasurements')"
        @click="measurementsOpen = true"
      />
    </div>

    <q-dialog v-model="measurementsOpen">
      <q-card class="glass border-radius-all person-measurements-dialog">
        <q-toolbar>
          <q-toolbar-title class="text-body1">
            {{ selected ? selected.name || t('persons.unnamed') : '' }} ·
            {{ t('fields.measurements') }}
          </q-toolbar-title>
        </q-toolbar>
        <q-card-section class="person-measurements-dialog__body">
          <BodyMeasurements v-if="selected" :model-value="selected.measurements" readonly />
        </q-card-section>
        <q-card-actions align="right" class="q-px-md q-pb-md">
          <q-btn
            class="glass-btn glass-text border-radius-all"
            :label="t('common.close')"
            v-close-popup
          />
        </q-card-actions>
      </q-card>
    </q-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import { usePersonStore } from 'src/stores/personStore';
import type { Person } from 'src/types/extendedPerson';
import BodyMeasurements from './BodyMeasurements.vue';

const props = withDefaults(
  defineProps<{ modelValue: string | null; readonly?: boolean; label?: string }>(),
  { readonly: false },
);
const emit = defineEmits<{ 'update:modelValue': [id: string | null] }>();

const { t } = useI18n();
const store = usePersonStore();
const measurementsOpen = ref(false);

const options = computed(() =>
  store.persons.map((person) => ({
    label: person.name || t('persons.unnamed'),
    value: person.id,
    person,
  })),
);
const selected = computed(() => store.persons.find((p) => p.id === props.modelValue));
const selection = computed({
  get: () => props.modelValue,
  set: (id: string | null) => emit('update:modelValue', id),
});

function photoFor(person: Person): string | undefined {
  const path = person.fotoPreviewPath || person.fotoPath;
  return path ? convertFileSrc(path) : undefined;
}

onMounted(() => store.loadPersons());
</script>

<style scoped>
.person-thumb {
  border: 1px solid var(--it-border-soft);
  background: var(--it-surface-soft);
}

.person-measurements-dialog {
  width: min(720px, calc(100vw - 24px));
}

.person-measurements-dialog__body {
  max-height: 75vh;
  overflow-y: auto;
}
</style>
