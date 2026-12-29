<!--
SizeInput.vue - Pattern size editor with two switchable input methods.

Both modes edit the same {@link SizeSpec[]} model, so switching is lossless:
  - "chips": grouped toggle chips + custom sizes (SizeChips) — adds/removes
    `label` specs; values covered by a range show as selected.
  - "text": the free-text parser field with a live parsed preview — creates
    ranges and labels.

The text field keeps a local draft while the user types, so a partially typed
token is never rewritten from the model. On parse errors it emits
`update:invalid` so the host can block saving.

Read-only mode shows all sizes as chips (labels + range-expanded), no controls.
-->
<template>
  <div class="column q-gutter-sm">
    <!-- Read-only: all sizes as chips (labels + range-expanded), no controls. -->
    <SizeChipsView v-if="readonly" :sizes="modelValue" />

    <template v-else>
      <q-btn-toggle
        v-model="mode"
        dense
        flat
        no-caps
        toggle-color="primary"
        :options="[
          { value: 'chips', label: t('sizes.mode.chips') },
          { value: 'text', label: t('sizes.mode.text') },
        ]"
      />

      <!-- Chips mode: grouped toggle chips + custom sizes (edits label specs). -->
      <div v-if="mode === 'chips'" class="column q-gutter-xs">
        <div v-if="rangeSummary" class="text-caption text-muted">
          {{ t('sizes.rangesOnly') }}: {{ rangeSummary }}
        </div>
        <SizeChips v-model="modelValue" />
      </div>

      <!-- Text mode: free-text parser field with a live parsed preview. -->
      <div v-else class="column q-gutter-xs">
        <q-input
          :model-value="draft"
          dense
          outlined
          :placeholder="t('sizes.placeholder')"
          :hint="t('sizes.hint')"
          :error="errors.length > 0"
          @update:model-value="onInput"
        />

        <SizeChipsView :sizes="specs" />

        <div v-if="stepNotes.length > 0" class="text-caption text-muted">
          {{ t('sizes.preview') }}: {{ stepNotes.join(', ') }}
        </div>
        <div v-if="errors.length > 0" class="text-caption text-negative">
          {{ t('sizes.invalid') }}: {{ errors.join(', ') }}
        </div>
      </div>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import SizeChips from './SizeChips.vue';
import SizeChipsView from './SizeChipsView.vue';
import { describeRange, parseSizeInput, specsToText, type SizeSpec } from './sizes';

defineProps<{ readonly?: boolean }>();
const modelValue = defineModel<SizeSpec[]>({ required: true });

/** Emitted when the current draft has parse errors (host blocks saving). */
const emit = defineEmits<{ 'update:invalid': [invalid: boolean] }>();

const { t } = useI18n();

const mode = ref<'chips' | 'text'>('chips');

/**
 * Editable text. Seeded from the model on mount and re-seeded only when the
 * model changes from outside while the user is not actively editing, so typing
 * `56-` or `56-104,` is never clobbered by a re-render.
 */
const draft = ref(specsToText(modelValue.value));
const editing = ref(false);

watch(modelValue, (specs) => {
  if (editing.value) return;
  const next = specsToText(specs);
  if (next !== draft.value) draft.value = next;
});

const errors = ref<string[]>([]);

/** Live-parsed specs for the draft; rendered as a chip preview. */
const specs = ref<SizeSpec[]>(modelValue.value);

/** Compact read-only summary of range specs (edited only in text mode). */
const rangeSummary = computed(() =>
  modelValue.value
    .filter((s): s is Extract<SizeSpec, { kind: 'range' }> => s.kind === 'range')
    .map((s) => `${s.from}–${s.to}`)
    .join(', '),
);

/** Human-readable step hint per numeric range, so a band default stays visible.
 *  When the step does not land on `to`, the range end is noted as excluded. */
const stepNotes = computed(() =>
  specs.value
    .filter((s): s is Extract<SizeSpec, { kind: 'range' }> => s.kind === 'range')
    .map((s) => {
      const info = describeRange(s);
      if (!info) return null;
      const note = `${s.from}-${s.to}: ${t('sizes.step')} ${info.step}`;
      return info.coversEnd ? note : `${note} (${t('sizes.endNotInStep', { value: s.to })})`;
    })
    .filter((note): note is string => note != null),
);

const onInput = (value: string | number | null) => {
  editing.value = true;
  draft.value = String(value ?? '');
  const parsed = parseSizeInput(draft.value);
  specs.value = parsed.specs;
  errors.value = parsed.errors;
  emit('update:invalid', parsed.errors.length > 0);
  // Persist only fully valid input; an invalid draft never overwrites saved data.
  if (parsed.errors.length === 0) modelValue.value = parsed.specs;
};

/** Re-seed the draft from the model when entering text mode (lossless). */
watch(mode, (next) => {
  if (next === 'text') {
    draft.value = specsToText(modelValue.value);
    specs.value = modelValue.value;
    errors.value = [];
    editing.value = false;
    emit('update:invalid', false);
  }
});
</script>
