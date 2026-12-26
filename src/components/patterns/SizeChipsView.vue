<!--
SizeChipsView.vue - Read-only grouped size chips.

Renders sizes as chips grouped under their `sizes.<group>` heading when a group
is set, with the stable "One Size" value localized. Two modes:
  - expanded (default): label specs and the values expanded from range specs —
    used by the read-only detail view ({@link SizeInput}) and the text preview.
  - collapsed (`collapsed`): each range spec becomes ONE `"<from>–<to>"` chip
    (no expansion) — used by the compact pattern card ({@link PatternCard}).

Shared by both so the group headings and chip styling stay identical.
An optional `limit` caps the chips (in collapsed mode only label chips are
capped; collapsed range chips are always kept) and appends a `+n` chip.
-->
<template>
  <div v-if="groups.length === 0" class="text-caption text-muted">{{ t('sizes.none') }}</div>
  <div v-else class="column q-gutter-xs">
    <div v-for="(entry, i) in groups" :key="i" class="column">
      <div v-if="entry.group" class="text-caption text-muted">{{ t(`sizes.${entry.group}`) }}</div>
      <div class="row q-gutter-xs items-center">
        <q-chip
          v-for="(chip, ci) in entry.chips"
          :key="`${entry.group}-${ci}`"
          dense
          class="glass-bg-primary border-radius-all"
        >
          {{ chip.text }}
        </q-chip>
      </div>
    </div>
    <div v-if="remaining > 0" class="row q-gutter-xs items-center">
      <q-chip dense class="glass-bg-dark border-radius-all">{{
        t('sizes.more', { count: remaining })
      }}</q-chip>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { expandSizes, ONE_SIZE, type SizeGroupId, type SizeSpec } from './sizes';

const props = defineProps<{ sizes: SizeSpec[]; limit?: number; collapsed?: boolean }>();

const { t } = useI18n();

/** Localize the stable "One Size" value; other values show verbatim. */
const displayValue = (value: string): string => (value === ONE_SIZE ? t('sizes.oneSize') : value);

/** A chip plus whether a `limit` may drop it (collapsed ranges are never dropped). */
type Chip = { text: string; cappable: boolean };
type ChipGroup = { group: SizeGroupId | null; chips: Chip[] };

const pushChip = (groups: ChipGroup[], group: SizeGroupId | null, chip: Chip) => {
  const entry = groups.find((g) => g.group === group);
  if (entry) entry.chips.push(chip);
  else groups.push({ group, chips: [chip] });
};

/** Collapsed: one chip per spec (a range collapses to `"<from>–<to>"`). */
const collapsedGroups = computed<ChipGroup[]>(() => {
  const groups: ChipGroup[] = [];
  for (const spec of props.sizes) {
    const chip: Chip =
      spec.kind === 'range'
        ? { text: `${spec.from}–${spec.to}`, cappable: false }
        : { text: displayValue(spec.value), cappable: true };
    pushChip(groups, spec.group, chip);
  }
  return groups;
});

/** Expanded: ranges expand to their concrete values. */
const expandedGroups = computed<ChipGroup[]>(() => {
  const groups: ChipGroup[] = [];
  for (const spec of props.sizes) {
    for (const value of expandSizes([spec]))
      pushChip(groups, spec.group, { text: displayValue(value), cappable: true });
  }
  return groups;
});

const allGroups = computed(() => (props.collapsed ? collapsedGroups.value : expandedGroups.value));

/** Capped to `limit` cappable chips, with a `+n` remainder of the dropped ones. */
const capped = computed(() => {
  if (props.limit == null) return { groups: allGroups.value, remaining: 0 };
  const groups: ChipGroup[] = [];
  let remaining = 0;
  let used = 0;
  for (const entry of allGroups.value) {
    const chips: Chip[] = [];
    for (const chip of entry.chips) {
      if (chip.cappable && used >= props.limit) {
        remaining += 1;
        continue;
      }
      if (chip.cappable) used += 1;
      chips.push(chip);
    }
    if (chips.length > 0) groups.push({ group: entry.group, chips });
  }
  return { groups, remaining };
});

const groups = computed(() => capped.value.groups);
const remaining = computed(() => capped.value.remaining);
</script>
