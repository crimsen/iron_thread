<!--
ProjectPatternsField.vue - Pattern selection with a single per-pattern size choice.

Renders the id multi-select for choosing patterns, then one compact row per
selected pattern: name · chosen size chip (or "—") · a button that opens a size
picker dialog. The dialog offers the pattern's available sizes as grouped
single-select chips plus a free-text custom size. Nothing is written until OK;
Cancel discards. The chosen value is stored as a stable token ({@link sizeToken})
so `K50`/`D50`/`H50` stay distinguishable. A custom size is project-only and
never written back to the pattern catalog. Read-only shows the chosen chip only.
-->
<template>
  <div class="column q-gutter-sm">
    <q-select
      :model-value="selectedIds"
      :options="options"
      option-label="name"
      option-value="id"
      multiple
      use-input
      :readonly="readonly"
      :label="t('fields.patterns')"
      map-options
      emit-value
      @update:model-value="onSelectionChange"
      @filter="filterFn"
      input-debounce="0"
    >
      <template v-slot:selected-item="scope">
        <q-chip
          :removable="!readonly"
          @remove="scope.removeAtIndex(scope.index)"
          class="glass-bg-primary glass-text q-ma-xs"
        >
          {{ patternLabel(scope.opt) }}
        </q-chip>
      </template>
      <template v-slot:option="scope">
        <q-item v-bind="scope.itemProps">
          <q-item-section>
            <q-item-label>{{ patternLabel(scope.opt) }}</q-item-label>
            <q-item-label caption v-if="scope.opt.designer">{{ scope.opt.designer }}</q-item-label>
          </q-item-section>
        </q-item>
      </template>
    </q-select>

    <!-- One compact row per selected pattern. -->
    <div v-for="pattern in selectedPatterns" :key="pattern.id" class="column q-gutter-xs">
      <div class="row items-center q-gutter-xs">
        <div class="col text-body2 ellipsis">{{ patternLabel(pattern) }}</div>

        <!-- Edit: chosen chip or "—" plus the picker button. -->
        <template v-if="!readonly">
          <q-chip v-if="chosen(pattern.id)" dense class="glass-bg-primary border-radius-all">
            {{ displayValue(chosen(pattern.id)!.value) }}
          </q-chip>
          <span v-else class="text-muted">—</span>
          <q-btn
            dense
            flat
            :label="t('sizes.choose')"
            class="glass-btn glass-text border-radius-all"
            @click="openDialog(pattern.id)"
          />
        </template>
      </div>

      <!-- Read-only: the chosen chip with its heading; nothing when unset. -->
      <template v-if="readonly && chosen(pattern.id)">
        <div v-if="chosen(pattern.id)!.group" class="text-caption text-muted">
          {{ t(`sizes.${chosen(pattern.id)!.group}`) }}
        </div>
        <div class="row q-gutter-xs items-center">
          <q-chip dense class="glass-bg-primary border-radius-all">
            {{ displayValue(chosen(pattern.id)!.value) }}
          </q-chip>
        </div>
      </template>
    </div>

    <!-- Size picker dialog (one at a time, bound to the pattern being edited). -->
    <q-dialog :model-value="dialogPatternId !== null" @update:model-value="closeDialog">
      <q-card v-if="dialogPattern" class="glass border-radius-all" style="min-width: 280px">
        <q-card-section>
          <div class="text-subtitle1 text-weight-bold">{{ t('sizes.dialogTitle') }}</div>
          <div class="text-caption text-muted">{{ patternLabel(dialogPattern) }}</div>
        </q-card-section>

        <q-card-section class="column q-gutter-sm">
          <div v-if="dialogGroups.length > 0" class="column q-gutter-sm">
            <div
              v-for="(entry, gi) in dialogGroups"
              :key="gi"
              class="column"
              role="radiogroup"
              :aria-label="t('fields.patternSize')"
            >
              <div v-if="entry.group" class="text-caption text-muted">
                {{ t(`sizes.${entry.group}`) }}
              </div>
              <div class="row q-gutter-xs">
                <q-chip
                  v-for="value in entry.values"
                  :key="sizeToken({ group: entry.group, value })"
                  clickable
                  dense
                  role="radio"
                  class="border-radius-all"
                  :class="
                    draftToken === sizeToken({ group: entry.group, value })
                      ? 'glass-bg-primary'
                      : 'glass-bg-dark'
                  "
                  :aria-checked="draftToken === sizeToken({ group: entry.group, value })"
                  @click="toggleDraft(entry.group, value)"
                >
                  {{ displayValue(value) }}
                </q-chip>
              </div>
            </div>
          </div>
          <div v-else class="text-caption text-muted">{{ t('sizes.none') }}</div>

          <q-input
            v-model="draftCustom"
            dense
            outlined
            :label="t('sizes.addCustom')"
            :placeholder="t('sizes.customPlaceholder')"
          />
        </q-card-section>

        <q-card-actions align="right">
          <q-btn flat :label="t('common.cancel')" class="glass-text" @click="closeDialog()" />
          <q-btn flat :label="t('common.save')" class="glass-text" @click="confirmDialog" />
        </q-card-actions>
      </q-card>
    </q-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeMount, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { usePatternStore } from 'src/stores/patternStore';
import { groupedSizes, ONE_SIZE, parseSizeToken, sizeToken, type SizeSpec } from './sizes';
import type { PatternForProject } from 'src/types/extendenProject';

defineProps<{ readonly?: boolean }>();
const modelValue = defineModel<PatternForProject[]>({ required: true });

const { t } = useI18n();
const patternStore = usePatternStore();

onBeforeMount(async () => {
  await patternStore.loadPatterns();
});

const filterText = ref('');

const selectedIds = computed(() => modelValue.value.map((p) => p.patternId));

const options = computed(() => {
  if (!filterText.value) return patternStore.patterns;
  const needle = filterText.value.toLowerCase();
  return patternStore.patterns.filter(
    (v) => v.name?.toLowerCase().includes(needle) || v.designer?.toLowerCase().includes(needle),
  );
});

/** Selected patterns resolved from the store, in selection order. */
const selectedPatterns = computed(() =>
  selectedIds.value
    .map((id) => patternStore.patterns.find((p) => p.id === id))
    .filter((p): p is (typeof patternStore.patterns)[number] => p != null),
);

/** Display name for a pattern, with an i18n fallback when unnamed. */
const patternLabel = (pattern: { id: number; name?: string | null }): string =>
  pattern.name || t('patterns.unnamed', { id: pattern.id });

/** Localize the stable "One Size" value; other values show verbatim. */
const displayValue = (value: string): string => (value === ONE_SIZE ? t('sizes.oneSize') : value);

const sizeFor = (id: number): string =>
  modelValue.value.find((p) => p.patternId === id)?.size ?? '';

/** The chosen size for a pattern, parsed back into group + value (null when unset). */
const chosen = (
  id: number,
): { group: ReturnType<typeof parseSizeToken>['group']; value: string } | null => {
  const token = sizeFor(id);
  return token ? parseSizeToken(token) : null;
};

// ── Picker dialog ──────────────────────────────────────────

/** Pattern id whose picker dialog is open (`null` = closed). */
const dialogPatternId = ref<number | null>(null);

/** Draft chip selection and draft custom size; only committed on OK. */
const draftToken = ref('');
const draftCustom = ref('');

const dialogPattern = computed(() =>
  dialogPatternId.value == null
    ? undefined
    : patternStore.patterns.find((p) => p.id === dialogPatternId.value),
);

/** Grouped available sizes for the dialog's pattern (empty when it has no specs). */
const dialogGroups = computed(() =>
  dialogPattern.value ? groupedSizes((dialogPattern.value.sizes as SizeSpec[] | null) ?? []) : [],
);

/** Open the dialog for a pattern, seeding the draft from its current size. */
const openDialog = (id: number) => {
  dialogPatternId.value = id;
  draftToken.value = sizeFor(id);
  draftCustom.value = '';
};

/** Toggle a chip in the draft: tapping the already-selected one clears it. */
const toggleDraft = (group: ReturnType<typeof parseSizeToken>['group'], value: string) => {
  const token = sizeToken({ group, value });
  draftToken.value = draftToken.value === token ? '' : token;
};

/** Close the dialog and discard the draft. */
const closeDialog = () => {
  dialogPatternId.value = null;
  draftToken.value = '';
  draftCustom.value = '';
};

/** Commit the draft: a typed custom size wins, else the chosen chip. */
const confirmDialog = () => {
  if (dialogPatternId.value == null) return;
  const custom = draftCustom.value.trim();
  const next = custom ? sizeToken({ group: null, value: custom }) : draftToken.value || null;
  modelValue.value = modelValue.value.map((p) =>
    p.patternId === dialogPatternId.value ? { ...p, size: next } : p,
  );
  closeDialog();
};

/** Update the selection, preserving sizes of kept patterns and dropping the rest. */
const onSelectionChange = (ids: Array<number> | null) => {
  const next = ids ?? [];
  modelValue.value = next.map((patternId) => ({
    patternId,
    size: modelValue.value.find((p) => p.patternId === patternId)?.size ?? null,
  }));
};

const filterFn = (value: string, update: (callback: () => void) => void) => {
  update(() => {
    filterText.value = value;
  });
};
</script>
