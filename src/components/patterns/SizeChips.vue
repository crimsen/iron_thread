<!--
SizeChips.vue - Grouped size toggle chips (edit mode).

Shows one chip section per size group plus a free "custom size" input. Toggles
add/remove `label` specs on the shared {@link SizeSpec[]} model. A value already
contained in a range spec appears selected but is not toggleable here (ranges
are edited in the text mode). Read-only display is owned by {@link SizeChipsView}.
-->
<template>
  <!-- One section per group, plus custom sizes. -->
  <div class="column q-gutter-sm">
    <div v-for="group in sizeGroups" :key="group.id">
      <div class="text-caption text-muted q-mb-xs">{{ t(`sizes.${group.id}`) }}</div>
      <div class="row q-gutter-xs">
        <q-chip
          v-for="value in group.values"
          :key="value"
          clickable
          dense
          class="border-radius-all"
          :class="chipClass(value, group.id)"
          :aria-pressed="isSelected(value, group.id)"
          :aria-disabled="isCovered(value, group.id)"
          @click="toggle(value, group.id)"
        >
          <span v-if="isCovered(value, group.id)" class="covered-marker" aria-hidden="true">•</span>
          {{ displayValue(value) }}
        </q-chip>
      </div>
    </div>

    <!-- Custom sizes: labels not offered by any group. -->
    <div v-if="customLabels.length > 0">
      <div class="text-caption text-muted q-mb-xs">{{ t('sizes.addCustom') }}</div>
      <div class="row q-gutter-xs">
        <q-chip
          v-for="spec in customLabels"
          :key="spec.value"
          dense
          removable
          class="glass-bg-primary border-radius-all"
          @remove="remove(spec.value)"
        >
          {{ displayValue(spec.value) }}
        </q-chip>
      </div>
    </div>

    <div class="row items-center q-gutter-xs">
      <q-input
        v-model="customInput"
        dense
        outlined
        :placeholder="t('sizes.customPlaceholder')"
        class="col"
        @keyup.enter="addCustom"
      />
      <q-btn
        dense
        flat
        icon="add"
        :label="t('common.add')"
        class="glass-btn glass-text border-radius-all"
        @click="addCustom"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import {
  expandSizes,
  ONE_SIZE,
  sizeGroups,
  sizeToken,
  type SizeGroupId,
  type SizeSpec,
} from './sizes';

const modelValue = defineModel<SizeSpec[]>({ required: true });

const { t } = useI18n();

/** All values offered by any group — used to tell custom labels apart. */
const groupValues = new Set(sizeGroups.flatMap((g) => g.values));

/** The group id a quick-pick group's labels carry (letters / one-size → none). */
const groupOf = (id: string): SizeGroupId | null =>
  id === 'kids' || id === 'women' || id === 'men' ? id : null;

/** All label specs on the model (range specs are not chip-toggleable). */
const labels = computed(() =>
  modelValue.value.filter((s): s is Extract<SizeSpec, { kind: 'label' }> => s.kind === 'label'),
);

/** Selected labels that are not part of any group. */
const customLabels = computed(() => labels.value.filter((s) => !groupValues.has(s.value)));

/** Tokens of values contained in a range spec (selected, but not toggleable here). */
const coveredTokens = computed(() => {
  const tokens = new Set<string>();
  for (const spec of modelValue.value) {
    if (spec.kind !== 'range') continue;
    for (const value of expandSizes([spec])) tokens.add(sizeToken({ group: spec.group, value }));
  }
  return tokens;
});

const isSelected = (value: string, groupId: string): boolean => {
  const token = sizeToken({ group: groupOf(groupId), value });
  return coveredTokens.value.has(token) || labels.value.some((s) => sizeToken(s) === token);
};

const isCovered = (value: string, groupId: string): boolean =>
  coveredTokens.value.has(sizeToken({ group: groupOf(groupId), value }));

/** Selected → primary, range-covered → dark (non-color marker added separately). */
const chipClass = (value: string, groupId: string): string =>
  isSelected(value, groupId) ? 'glass-bg-primary' : 'glass-bg-dark';

/** Localize the stable "One Size" value; other values show verbatim. */
const displayValue = (value: string): string => (value === ONE_SIZE ? t('sizes.oneSize') : value);

/** Toggle a group value as a label spec; no-op for range-covered values. */
const toggle = (value: string, groupId: string) => {
  const group = groupOf(groupId);
  const token = sizeToken({ group, value });
  if (coveredTokens.value.has(token)) return;
  const exists = labels.value.some((s) => sizeToken(s) === token);
  modelValue.value = exists
    ? modelValue.value.filter((s) => !(s.kind === 'label' && sizeToken(s) === token))
    : [...modelValue.value, { kind: 'label', value, group }];
};

const customInput = ref('');

/** Append a trimmed, de-duplicated custom label (no-op when blank/duplicate). */
const addCustom = () => {
  const value = customInput.value.trim();
  const token = sizeToken({ group: null, value });
  if (
    !value ||
    coveredTokens.value.has(token) ||
    labels.value.some((s) => sizeToken(s) === token)
  ) {
    customInput.value = '';
    return;
  }
  modelValue.value = [...modelValue.value, { kind: 'label', value, group: null }];
  customInput.value = '';
};

const remove = (value: string) => {
  modelValue.value = modelValue.value.filter((s) => !(s.kind === 'label' && s.value === value));
};
</script>

<style lang="scss" scoped>
/* Non-colour selected marker for range-covered values. */
.covered-marker {
  margin-right: 4px;
  font-weight: 700;
}
</style>
