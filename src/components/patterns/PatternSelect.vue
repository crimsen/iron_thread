<template>
  <q-select
    v-model="selectedPatternIds"
    :options="options"
    option-label="name"
    option-value="id"
    multiple
    use-input
    :readonly="readonly"
    :label="t('fields.patterns')"
    map-options
    emit-value
    @filter="filterFn"
    input-debounce="0"
  >
    <template v-slot:selected-item="scope">
      <q-chip
        :removable="!readonly"
        @remove="scope.removeAtIndex(scope.index)"
        color="primary"
        text-color="white"
        class="q-ma-xs"
      >
        {{ scope.opt.name || `Pattern #${scope.opt.id}` }}
      </q-chip>
    </template>
    <template v-slot:option="scope">
      <q-item v-bind="scope.itemProps">
        <q-item-section>
          <q-item-label>{{ scope.opt.name || 'Unnamed Pattern' }}</q-item-label>
          <q-item-label caption v-if="scope.opt.designer">{{ scope.opt.designer }}</q-item-label>
        </q-item-section>
      </q-item>
    </template>
  </q-select>
</template>

<script setup lang="ts">
import { usePatternStore } from 'src/stores/patternStore';
import { computed, onBeforeMount, ref } from 'vue';
import { useI18n } from 'vue-i18n';

const { t } = useI18n();

defineProps<{
  readonly?: boolean;
}>();

onBeforeMount(async () => {
  await patternStore.loadPatterns();
});

const filterText = ref('');

const model = defineModel<Array<number> | null>();

const selectedPatternIds = computed({
  get: () => model.value || [],
  set: (val: Array<number>) => {
    model.value = val;
  },
});

const options = computed(() => {
  if (!filterText.value) return patternStore.patterns;
  const needle = filterText.value.toLowerCase();
  return patternStore.patterns.filter(
    (v) => v.name?.toLowerCase().includes(needle) || v.designer?.toLowerCase().includes(needle),
  );
});

function filterFn(value: string, update: (callback: () => void) => void) {
  update(() => {
    filterText.value = value;
  });
}

const patternStore = usePatternStore();
</script>
