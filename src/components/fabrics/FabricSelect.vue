<template>
  <q-select
    v-model="overwriteModel"
    option-label="name"
    option-value="id"
    :options="options"
    multiple
    use-input
    :readonly="readonly"
    :label="t('fabrics.title')"
    map-options
    emit-value
    @filter="filterFn"
    input-debounce="0"
  >
    <template v-slot:selected-item="scope">
      <div class="selected-fabric row items-center no-wrap">
        <q-avatar size="28px" class="selected-fabric-avatar">
          <img v-if="thumbSrc(scope.opt)" :src="thumbSrc(scope.opt)" />
          <q-icon v-else name="inventory_2" size="16px" />
        </q-avatar>
        <span class="ellipsis selected-fabric-name q-mr-xs">{{ scope.opt?.name || '—' }}</span>
        <div
          v-if="model && model[scope.index] && (!readonly || lengthValue(scope.index) !== '')"
          class="selected-fabric-measure"
        >
          <input
            v-if="!readonly"
            class="selected-fabric-figure"
            type="number"
            inputmode="decimal"
            :value="lengthValue(scope.index)"
            @input="(e) => updateLength(scope.index, (e.target as HTMLInputElement).value)"
            @click.stop
          />
          <span v-else class="selected-fabric-figure-text">{{ lengthValue(scope.index) }}</span>
          <span class="selected-fabric-unit">{{ settings.lengthUnit }}</span>
        </div>
        <q-btn
          v-if="!readonly"
          flat
          round
          dense
          size="xs"
          icon="close"
          @click.stop.prevent="scope.removeAtIndex?.(scope.index)"
        />
      </div>
    </template>
    <template v-slot:option="scope">
      <q-item v-bind="scope.itemProps">
        <q-item-section avatar>
          <q-avatar size="32px">
            <img v-if="thumbSrc(scope.opt)" :src="thumbSrc(scope.opt)" />
            <q-icon v-else name="inventory_2" />
          </q-avatar>
        </q-item-section>
        <q-item-section>
          <q-item-label>{{ scope.opt?.name || '—' }}</q-item-label>
        </q-item-section>
      </q-item>
    </template>
  </q-select>
</template>

<script setup lang="ts">
import { useFabricStore } from 'src/stores/fabricStore';
import { useSettingsStore } from 'src/stores/settingsStore';
import { computed, onBeforeMount, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import { fromMeters, toMeters } from 'src/utils';

const { t } = useI18n();
const settings = useSettingsStore();

onBeforeMount(async () => {
  await fabricStore.loadFabrics();
});

const filterText = ref('');

/** Thumbnail source for a fabric: the downscaled preview (fallback: the original). */
const thumbSrc = (fabric?: { fotoPreviewPath?: string | null; fotoPath?: string | null }) => {
  const path = fabric?.fotoPreviewPath ?? fabric?.fotoPath;
  return path ? convertFileSrc(path) : undefined;
};

/** Display value of a selected item's length, converted into the configured unit. */
const lengthValue = (index: number): number | '' => {
  const item = model.value?.[index];
  if (!item || item.length == null) return '';
  return Number(fromMeters(item.length, settings.lengthUnit).toFixed(2));
};

/** Store the entered length back as canonical meters. */
const updateLength = (index: number, val: number | string | null) => {
  const item = model.value?.[index];
  if (!item) return;
  if (val === null || val === '' || val === undefined || Number.isNaN(Number(val))) {
    item.length = undefined;
  } else {
    item.length = toMeters(Number(val), settings.lengthUnit);
  }
};

const options = computed(() => {
  // Hidden fabrics that are already selected stay available (so existing
  // project references render); hidden fabrics cannot be newly selected.
  const selectedIds = model.value?.map((m) => m.fabricId) ?? [];
  const hiddenSelected = fabricStore.hiddenFabrics.filter((f) => selectedIds.includes(f.id));
  let all = [...fabricStore.fabrics, ...hiddenSelected];
  if (props.forbiddenToShow) {
    all = all.filter((p) => !props.forbiddenToShow?.some((p1) => p.id == p1));
  }
  if (!filterText.value) return all;

  const needle = filterText.value.toLowerCase();
  return all.filter((v) => v.name?.toLowerCase().includes(needle));
});

function filterFn(value: string, update: (callback: () => void) => void) {
  update(() => {
    filterText.value = value;
  });
}
const model = defineModel<Array<{ fabricId: number; length?: number | undefined }> | null>();
const overwriteModel = computed({
  get: () => model.value?.map(({ fabricId }) => fabricId),
  set: (val: Array<number>) => {
    const retVal = model.value?.filter((m) => val.includes(m.fabricId)) || [];
    const notIncluded = val.filter((v) => {
      if (retVal.findIndex((r) => r.fabricId == v) >= 0) return false;
      return true;
    });
    notIncluded.forEach((v) => {
      retVal.push({ fabricId: v, length: undefined });
    });
    model.value = retVal;
  },
});
const props = defineProps<{
  readonly?: boolean;
  forbiddenToShow?: Array<number | null>;
}>();

const fabricStore = useFabricStore();
</script>

<style lang="scss" scoped>
.selected-fabric {
  max-width: 100%;
  padding: 2px 4px;
  margin: 2px;
  border-radius: var(--it-radius-sm);
  background: var(--it-surface-soft);
  border: 1px solid var(--it-border-soft);
}
.selected-fabric-avatar {
  overflow: hidden;
  margin-right: 6px;
  border: 1px solid var(--it-border-soft);
}
.selected-fabric-name {
  max-width: 90px;
}
// Compact inline measure field, styled with the app's design tokens (field/chip look).
.selected-fabric-measure {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 28px;
  padding: 0 8px;
  border-radius: 10px; // wie .q-field__control
  background: var(--it-surface-soft);
  border: 1px solid var(--it-border-soft);
}
.selected-fabric-figure {
  width: 46px;
  height: 28px;
  line-height: 28px;
  padding: 0;
  border: none;
  outline: none;
  background: transparent;
  color: var(--it-text);
  font-size: 0.9rem;
  text-align: right;
  -moz-appearance: textfield;
  appearance: textfield;
}
.selected-fabric-figure::-webkit-outer-spin-button,
.selected-fabric-figure::-webkit-inner-spin-button {
  -webkit-appearance: none;
  margin: 0;
}
// Read-only value: same box as the input so the row keeps its alignment.
.selected-fabric-figure-text {
  display: inline-block;
  min-width: 46px;
  height: 28px;
  line-height: 28px;
  text-align: right;
  color: var(--it-text);
  font-size: 0.9rem;
}
.selected-fabric-unit {
  font-size: 0.85rem;
  line-height: 28px;
  color: var(--it-text-muted);
}
</style>
