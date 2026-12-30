<template>
  <div class="measurement-value" :class="`measurement-value--${placement}`">
    <div class="measurement-value__leader" aria-hidden="true"></div>
    <button
      v-if="!readonly"
      class="measurement-value__button"
      :aria-label="`${t(measurement.label)}: ${shownValue}. ${t('persons.editValue')}`"
      :data-measurement-anchor="measurement.key"
      type="button"
      @click="beginEdit"
    >
      <span class="measurement-value__label">{{ displayedLabel }}</span>
      <strong class="measurement-value__number">{{ shownValue }}</strong>
    </button>
    <div
      v-else
      class="measurement-value__readonly"
      :aria-label="`${t(measurement.label)}: ${shownValue}`"
    >
      <span class="measurement-value__label">{{ displayedLabel }}</span>
      <strong class="measurement-value__number">{{ shownValue }}</strong>
    </div>
    <q-dialog v-if="!readonly" v-model="editorOpen" @hide="onHide">
      <q-card
        class="glass border-radius-all measurement-editor"
        role="dialog"
        :aria-label="t(measurement.label)"
      >
        <q-card-section class="q-pb-sm">
          <div class="text-subtitle1">{{ t(measurement.label) }}</div>
          <div class="text-caption text-muted">{{ t(measurement.help) }}</div>
          <q-input
            v-model="draft"
            class="q-mt-sm"
            dense
            outlined
            autofocus
            inputmode="decimal"
            suffix="cm"
            :aria-label="t(measurement.label)"
            :error="invalid"
            :error-message="invalid ? t('persons.invalidValue') : undefined"
            @keydown.enter.prevent="save"
          />
        </q-card-section>
        <q-card-actions align="right" class="q-px-md q-pb-md">
          <q-btn
            class="glass-btn glass-text border-radius-all"
            :label="t('common.clear')"
            @click="clear"
          />
          <q-btn
            class="glass-btn glass-bg-primary glass-text border-radius-all"
            :label="t('common.confirm')"
            @click="save"
          />
        </q-card-actions>
      </q-card>
    </q-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import type { Measurement } from './measurements';
import { formatCentimeters, isMeasurementValid, parseCentimeters } from './measurements';

const props = defineProps<{
  measurement: Measurement;
  modelValue?: number | undefined;
  readonly?: boolean;
  placement?: 'left' | 'right' | 'list';
}>();

const emit = defineEmits<{
  'update:modelValue': [value: number | undefined];
  'update:invalid': [value: boolean];
}>();

const { t, locale } = useI18n();
const editorOpen = ref(false);
const draft = ref('');
const invalid = ref(false);
const shownValue = computed(() => formatCentimeters(props.modelValue, locale.value));
const displayedLabel = computed(() =>
  props.placement === 'list'
    ? t(props.measurement.label)
    : t(`measurements.shortLabels.${props.measurement.key}`),
);

function resetInvalid() {
  if (!invalid.value) return;
  invalid.value = false;
  emit('update:invalid', false);
}

function beginEdit() {
  draft.value = props.modelValue == null ? '' : String(Number((props.modelValue * 100).toFixed(1)));
  resetInvalid();
  editorOpen.value = true;
}

function onHide() {
  resetInvalid();
}

watch(() => props.modelValue, resetInvalid);

function save() {
  const parsed = parseCentimeters(draft.value);
  if (
    parsed === null ||
    (parsed !== undefined && !isMeasurementValid(props.measurement.key, parsed))
  ) {
    invalid.value = true;
    emit('update:invalid', true);
    return;
  }
  invalid.value = false;
  emit('update:invalid', invalid.value);
  emit('update:modelValue', parsed);
  editorOpen.value = false;
}

function clear() {
  draft.value = '';
  invalid.value = false;
  emit('update:invalid', false);
  emit('update:modelValue', undefined);
  editorOpen.value = false;
}
</script>

<style scoped>
.measurement-value {
  position: relative;
  z-index: 0;
  display: flex;
  min-width: 0;
  align-items: center;
}

.measurement-value__button,
.measurement-value__readonly {
  position: relative;
  z-index: 1;
  display: flex;
  min-width: 0;
  min-height: 48px;
  flex-direction: column;
  justify-content: center;
  padding: 4px 8px;
  border: 1px solid var(--it-border);
  border-radius: var(--it-radius-sm);
  background: var(--it-surface);
  color: var(--it-text);
  font: inherit;
  line-height: 1.25;
  text-align: left;
  max-width: 100%;
}

.measurement-value__button {
  cursor: pointer;
  transition:
    background-color 140ms ease,
    border-color 140ms ease;
}

.measurement-value__button:hover {
  background: var(--it-surface-hover);
}

.measurement-value__button:focus-visible {
  outline: 2px solid var(--q-primary);
  outline-offset: 2px;
}

.measurement-value--left .measurement-value__button,
.measurement-value--left .measurement-value__readonly {
  align-items: flex-end;
  text-align: right;
}

.measurement-value--right .measurement-value__button,
.measurement-value--right .measurement-value__readonly {
  align-items: flex-start;
  text-align: left;
}

.measurement-value__label {
  max-width: 100%;
  color: var(--it-text-muted);
  font-size: 0.68rem;
  line-height: 1.1;
  hyphens: auto;
  overflow-wrap: break-word;
}

.measurement-value__number {
  font-size: 0.82rem;
  font-variant-numeric: tabular-nums;
  font-weight: 500;
  white-space: nowrap;
}

.measurement-editor {
  width: min(320px, calc(100vw - 32px));
}

.measurement-value__leader {
  position: absolute;
  z-index: -1;
  width: 14px;
  border-top: 1px solid var(--it-border);
}

.measurement-value--left .measurement-value__leader {
  right: -14px;
}

.measurement-value--right .measurement-value__leader {
  left: -14px;
}

.figure-callouts .measurement-value {
  position: absolute;
  top: var(--callout-top);
  right: 0;
  left: 0;
  transform: translateY(-50%);
}

.measurement-value--left .measurement-value__leader {
  width: 18px;
}

.measurement-value--right .measurement-value__leader {
  width: 18px;
}

.measurement-list .measurement-value {
  width: 100%;
  justify-self: stretch;
}

.measurement-list .measurement-value__leader {
  display: none;
}

.measurement-list .measurement-value__button,
.measurement-list .measurement-value__readonly {
  width: 100%;
  min-height: 44px;
  flex-direction: row;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 4px;
  border-color: transparent;
  background: transparent;
  text-align: left;
}
</style>
