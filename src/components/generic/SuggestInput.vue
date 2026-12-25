<template>
  <!-- Keeps the plain q-input look; suggestions appear in a menu below the field. -->
  <div class="suggest-input">
    <q-input
      :model-value="text"
      :label="label"
      :readonly="readonly"
      @update:model-value="onInput"
      @focus="onFocus"
      @blur="onBlur"
    />
    <q-menu
      v-model="open"
      anchor="bottom left"
      self="top left"
      :offset="[0, 4]"
      fit
      no-focus
      no-refocus
    >
      <q-list dense>
        <q-item v-for="item in filtered" :key="item" clickable @click="pick(item)">
          <q-item-section>{{ item }}</q-item-section>
        </q-item>
      </q-list>
    </q-menu>
  </div>
</template>

<script setup lang="ts">
/**
 * @file SuggestInput.vue
 *
 * Text field with autocomplete: identical to a `q-input`, but offers matching values
 * from already-saved records in a menu while typing. Free text is always allowed — the
 * field never forces a suggestion.
 *
 * The suggestion source is resolved here (not in `GenericInputs`), so the generic form
 * only touches the stores when such a field is actually rendered.
 */
import { computed, onBeforeUnmount, ref } from 'vue';
import { filterSuggestions, useSuggestions } from './suggestions';
import type { SuggestionSource } from './genericType';

const props = defineProps<{
  /** Which saved records provide the suggestions. */
  source?: SuggestionSource | undefined;
  label?: string;
  readonly?: boolean | undefined;
}>();

const model = defineModel<string | null>();

/** `q-input` works on a plain string; an emptied field is stored as `null`. */
const text = computed({
  get: () => model.value ?? '',
  set: (value: string) => {
    model.value = value === '' ? null : value;
  },
});

const options = useSuggestions(props.source);
const filtered = computed(() => filterSuggestions(options.value, text.value));

const open = ref(false);
let blurTimer: ReturnType<typeof setTimeout> | undefined;

const onFocus = () => {
  clearTimeout(blurTimer);
  if (filtered.value.length > 0) open.value = true;
};

/** A short delay lets a click on a suggestion land before the menu closes. */
const onBlur = () => {
  blurTimer = setTimeout(() => {
    open.value = false;
  }, 150);
};

const onInput = (value: string | number | null) => {
  text.value = value == null ? '' : String(value);
  if (filtered.value.length > 0) open.value = true;
};

const pick = (value: string) => {
  text.value = value;
  open.value = false;
};

onBeforeUnmount(() => clearTimeout(blurTimer));
</script>

<style scoped>
.suggest-input {
  width: 100%;
}
</style>
