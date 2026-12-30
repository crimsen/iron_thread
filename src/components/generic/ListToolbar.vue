<template>
  <div class="row items-center q-px-sm q-pb-sm q-gutter-sm">
    <q-input
      :model-value="modelValue"
      class="col"
      dense
      clearable
      :aria-label="t('list.search')"
      :placeholder="t('list.search')"
      @update:model-value="$emit('update:modelValue', String($event ?? ''))"
    >
      <template #prepend><q-icon name="search" /></template>
    </q-input>
    <q-btn
      v-if="filtersEnabled"
      flat
      round
      dense
      icon="filter_list"
      :aria-label="t('list.options')"
      @click="optionsOpen = true"
      ><q-badge v-if="activeFilterCount" floating rounded color="primary">{{
        activeFilterCount
      }}</q-badge></q-btn
    >
    <slot name="controls" />
  </div>
  <q-dialog v-model="optionsOpen" position="bottom">
    <div class="list-options glass border-radius-all">
      <div class="row items-center q-pa-md">
        <div class="text-subtitle1">{{ t('list.options') }}</div>
        <q-space />
        <q-btn flat round dense icon="close" :aria-label="t('common.close')" v-close-popup />
      </div>
      <div class="column q-pa-md q-gutter-sm">
        <slot name="view" />
        <slot name="trash" />
        <slot name="filters" />
      </div>
    </div>
  </q-dialog>
</template>

<script setup lang="ts">
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';

defineProps<{ modelValue: string; filtersEnabled?: boolean; activeFilterCount?: number }>();
defineEmits<{ 'update:modelValue': [value: string] }>();
const { t } = useI18n();
const optionsOpen = ref(false);
</script>

<style scoped>
.list-options {
  width: min(100%, 560px);
  max-height: 85vh;
}
</style>
