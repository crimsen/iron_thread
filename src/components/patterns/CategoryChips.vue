<template>
  <div class="column q-gutter-sm">
    <template v-for="axis in categoryAxes" :key="axis.id">
      <section>
        <div class="text-caption text-muted q-mb-xs">{{ t(`categories.axes.${axis.id}`) }}</div>
        <div class="row items-center q-gutter-xs">
          <q-chip
            v-for="value in visiblePresetValues(axis.id)"
            :key="value"
            dense
            :clickable="!readonly"
            class="border-radius-all"
            :class="isSelected(axis.id, value) ? 'glass-bg-primary' : 'glass-bg-dark'"
            :aria-pressed="isSelected(axis.id, value)"
            @click="toggle(axis.id, value)"
          >
            {{ t(`categories.values.${value}`) }}
          </q-chip>
          <q-chip
            v-for="tag in customTags(axis.id)"
            :key="tag.value"
            dense
            :removable="!readonly"
            class="glass-bg-primary border-radius-all"
            @remove="remove(tag)"
          >
            {{ tag.value }}
          </q-chip>
        </div>
        <div v-if="!readonly" class="row items-center q-gutter-xs q-mt-xs">
          <q-input
            v-model="customInputs[axis.id]"
            dense
            outlined
            class="col"
            :aria-label="t('categories.customFor', { axis: t(`categories.axes.${axis.id}`) })"
            :placeholder="t('categories.custom')"
            @keyup.enter="addCustom(axis.id)"
          />
          <q-btn dense flat icon="add" :aria-label="t('common.add')" @click="addCustom(axis.id)" />
        </div>
      </section>
    </template>
    <div v-if="readonly && modelValue.length === 0" class="text-caption text-muted">
      {{ t('categories.none') }}
    </div>
  </div>
</template>

<script setup lang="ts">
import { reactive } from 'vue';
import { useI18n } from 'vue-i18n';
import { addCategory, categoryAxes, removeCategory, type CategoryTag } from './categories';

const props = defineProps<{ readonly?: boolean }>();
const modelValue = defineModel<CategoryTag[]>({ required: true });
const { t } = useI18n();
const customInputs = reactive<Record<string, string>>({});

const isSelected = (axis: string, value: string) =>
  modelValue.value.some((tag) => tag.axis === axis && tag.value === value);
const visiblePresetValues = (axis: string) =>
  categoryAxes
    .find((item) => item.id === axis)
    ?.values.filter((value) => !props.readonly || isSelected(axis, value)) ?? [];
const customTags = (axis: string) => {
  const presetValues = categoryAxes.find((item) => item.id === axis)?.values as
    | readonly string[]
    | undefined;
  return modelValue.value.filter((tag) => tag.axis === axis && !presetValues?.includes(tag.value));
};
const toggle = (axis: string, value: string) => {
  if (props.readonly) return;
  const tag = { axis, value };
  modelValue.value = isSelected(axis, value)
    ? removeCategory(modelValue.value, tag)
    : addCategory(modelValue.value, tag);
};
const addCustom = (axis: string) => {
  const value = (customInputs[axis] ?? '').trim();
  if (value) modelValue.value = addCategory(modelValue.value, { axis, value });
  customInputs[axis] = '';
};
const remove = (tag: CategoryTag) => {
  modelValue.value = removeCategory(modelValue.value, tag);
};
</script>
