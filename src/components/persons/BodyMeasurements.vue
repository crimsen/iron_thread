<template>
  <section class="body-measurements">
    <div class="row items-center justify-between q-mb-sm">
      <h2 class="text-subtitle1 q-my-none">{{ t('fields.measurements') }}</h2>
      <q-btn-toggle
        v-model="side"
        class="view-toggle"
        dense
        flat
        no-caps
        toggle-color="primary"
        :options="[
          { value: 'front', label: t('persons.front') },
          { value: 'back', label: t('persons.back') },
        ]"
        :aria-label="t('persons.figureView')"
      />
    </div>

    <p class="text-caption text-muted q-mb-md">{{ t('persons.orientationNote') }}</p>

    <div class="figure-layout" :class="`figure-layout--${side}`">
      <div
        class="figure-callouts figure-callouts--left"
        :aria-label="t('persons.measurementsLeft')"
      >
        <MeasurementValue
          v-for="item in leftCallouts"
          :key="item.key"
          :measurement="item"
          :model-value="values[item.key]"
          :readonly="readonly"
          placement="left"
          :style="calloutStyle(item)"
          @update:model-value="update(item.key, $event)"
          @update:invalid="setInvalid(item.key, $event)"
        />
      </div>

      <svg
        class="body-figure"
        viewBox="136 76 296 612"
        role="img"
        :aria-label="t(side === 'front' ? 'persons.frontFigure' : 'persons.backFigure')"
      >
        <defs>
          <path
            id="body-side"
            d="M20 156
              C21 174 23 182 34 188 C49 195 63 195 76 201
              C93 208 95 226 97 247 C100 270 101 288 103 307
              C106 327 112 346 114 363 L118 386
              C122 394 127 402 128 412 L130 426
              C130 430 126 431 125 427 L121 416 L122 438
              C122 443 117 443 116 438 L112 421 L113 439
              C112 443 108 442 107 438 L103 421 L104 435
              C103 438 99 437 98 432 L94 414
              C92 407 95 399 96 391 C95 380 90 366 87 354
              C82 336 78 324 77 310 C75 290 68 267 65 247
              C61 261 54 276 53 294 C51 315 61 332 66 354
              C73 390 67 425 58 459 C53 480 48 501 48 520
              C54 553 49 581 43 610 C40 625 41 640 45 651
              C47 658 59 667 59 676 C56 681 40 682 29 681
              C22 680 21 675 23 667 C27 652 26 635 26 618
              C24 588 19 558 23 528 C25 503 17 477 11 450
              C7 435 4 421 0 418"
          />
        </defs>
        <g class="body-outline" transform="translate(284 0)">
          <use href="#body-side" />
          <use href="#body-side" transform="scale(-1 1)" />
          <path
            v-if="side === 'front'"
            class="figure-detail"
            d="M-20 156 C-28 147 -32 136 -32 123 C-34 105 -24 91 -12 87
              C3 82 18 86 26 96 C35 106 35 126 30 142 C25 154 12 167 2 170
              C-6 170 -13 163 -20 156
              M-39 202 C-27 197 -13 199 -6 204 M6 204 C18 198 30 198 41 203
              M-35 506 Q-39 514 -35 523 M35 506 Q39 514 35 523"
          />
          <path
            v-else
            class="figure-detail"
            d="M-20 156 C-29 147 -33 134 -33 121 C-35 104 -25 92 -13 87
              C3 82 18 86 26 96 C35 106 35 126 30 142 C28 148 24 154 20 156
              M0 180 C-4 196 -3 212 -1 226
              M-49 225 C-44 236 -37 239 -31 245 M49 225 C44 236 37 239 31 245
              M-46 646 Q-39 654 -39 669 M46 646 Q39 654 39 669"
          />
        </g>
        <g class="figure-leaders" aria-hidden="true">
          <line
            v-for="item in visibleCore"
            :key="item.key"
            :x1="item.anchor[0]"
            :y1="item.anchor[1]"
            :x2="item.anchor[0] < 284 ? 136 : 432"
            :y2="item.labelY"
          />
        </g>
      </svg>

      <div
        class="figure-callouts figure-callouts--right"
        :aria-label="t('persons.measurementsRight')"
      >
        <MeasurementValue
          v-for="item in rightCallouts"
          :key="item.key"
          :measurement="item"
          :model-value="values[item.key]"
          :readonly="readonly"
          placement="right"
          :style="calloutStyle(item)"
          @update:model-value="update(item.key, $event)"
          @update:invalid="setInvalid(item.key, $event)"
        />
      </div>
    </div>

    <div v-if="!readonly" class="q-mt-md">
      <q-btn
        flat
        no-caps
        :label="t(showAdvanced ? 'persons.hideAdvanced' : 'persons.showAdvanced')"
        :aria-expanded="showAdvanced"
        @click="showAdvanced = !showAdvanced"
      />
    </div>

    <div class="measurement-list q-mt-md" :aria-label="t('persons.allMeasurements')">
      <MeasurementValue
        v-for="item in listItems"
        :key="item.key"
        class="measurement-list__item"
        :measurement="item"
        :model-value="values[item.key]"
        :readonly="readonly"
        placement="list"
        @update:model-value="update(item.key, $event)"
        @update:invalid="setInvalid(item.key, $event)"
      />
    </div>
    <div v-if="invalid" class="text-negative text-caption q-mt-sm" role="alert">
      {{ t('persons.invalidValue') }}
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import MeasurementValue from './MeasurementValue.vue';
import { measurements, type MeasurementId } from './measurements';

const props = withDefaults(
  defineProps<{
    modelValue?: Partial<Record<MeasurementId, number>>;
    readonly?: boolean;
  }>(),
  {
    modelValue: () => ({}),
    readonly: false,
  },
);

const emit = defineEmits<{
  'update:modelValue': [value: Partial<Record<MeasurementId, number>>];
  'update:invalid': [value: boolean];
}>();

const { t } = useI18n();
const side = ref<'front' | 'back'>('front');
const showAdvanced = ref(false);
const invalidKeys = ref(new Set<MeasurementId>());
const invalid = computed(() => invalidKeys.value.size > 0);
const values = computed(() => props.modelValue ?? {});
const visibleCore = computed(() =>
  measurements.filter((item) => !item.advanced && item.view === side.value),
);
const leftCallouts = computed(() => visibleCore.value.filter((_, index) => index % 2 === 0));
const rightCallouts = computed(() => visibleCore.value.filter((_, index) => index % 2 === 1));
const listItems = computed(() =>
  measurements.filter((item) => props.readonly || showAdvanced.value || !item.advanced),
);

function update(key: MeasurementId, value: number | undefined) {
  const next = { ...values.value };
  if (value === undefined) delete next[key];
  else next[key] = value;
  emit('update:modelValue', next);
}

function calloutStyle(item: (typeof measurements)[number]) {
  const top = ((item.labelY - 76) / 612) * 100;
  return { '--callout-top': `clamp(24px, ${top}%, calc(100% - 24px))` };
}

function setInvalid(key: MeasurementId, value: boolean) {
  const next = new Set(invalidKeys.value);
  if (value) next.add(key);
  else next.delete(key);
  invalidKeys.value = next;
  emit('update:invalid', next.size > 0);
}
</script>

<style scoped>
.figure-layout {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(160px, 260px) minmax(0, 1fr);
  align-items: stretch;
  gap: 8px;
  padding: 24px 0;
  color: var(--it-text);
}

.body-figure {
  width: 100%;
  height: auto;
  align-self: start;
  overflow: visible;
}

.body-outline {
  fill: none;
  stroke: currentColor;
  stroke-width: 1.65;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.figure-detail {
  fill: none;
  stroke: currentColor;
  stroke-width: 1.2;
  stroke-linecap: round;
  stroke-linejoin: round;
  opacity: 0.55;
}

.figure-leaders {
  fill: none;
  stroke: currentColor;
  stroke-width: 0.8;
  opacity: 0.55;
}

.figure-leaders line {
  vector-effect: non-scaling-stroke;
}

.figure-callouts {
  position: relative;
  min-width: 0;
}

.figure-callouts--left :deep(.measurement-value) {
  position: absolute;
  top: var(--callout-top);
  right: 0;
  left: 0;
  transform: translateY(-50%);
  justify-self: end;
}

.figure-callouts--right :deep(.measurement-value) {
  position: absolute;
  top: var(--callout-top);
  right: 0;
  left: 0;
  transform: translateY(-50%);
  justify-self: start;
}

.measurement-list {
  display: grid;
  gap: 4px;
}

.measurement-list__item {
  border-bottom: 1px solid var(--it-border-soft);
}

@media (max-width: 440px) {
  .figure-layout {
    grid-template-columns: minmax(0, 1fr) 160px minmax(0, 1fr);
    gap: 4px;
  }
}
</style>
