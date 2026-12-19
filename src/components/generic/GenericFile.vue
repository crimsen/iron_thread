<template>
  <div class="relative-position self-center" style="width: fit-content">
    <!-- PDF icon display -->
    <div
      :class="`border-radius-all ${thumpnail ? 'thumpnail' : 'thumpnail-input'} self-center column items-center justify-center bg-grey-2`"
      style="cursor: pointer"
      @click="triggerUpload"
    >
      <q-icon name="picture_as_pdf" size="48px" color="red" />
      <div class="text-caption text-center q-px-sm">
        {{ displayText }}
      </div>
    </div>

    <!-- Delete button if a file is selected or paths exist -->
    <q-btn
      v-if="(localFile || hasPaths) && !readonly"
      class="glass-btn glass-bg-negative q-ma-sm absolute-top-right"
      icon="delete"
      round
      size="sm"
      style="z-index: 999; pointer-events: auto"
      @click.stop="deleteFile"
    />

    <slot></slot>

    <!-- Hidden file input accepting only PDFs -->
    <q-file
      v-if="!readonly"
      ref="fileInputRef"
      accept="application/pdf,.pdf"
      v-model="pdfFile"
      v-show="false"
      @update:modelValue="updateFile"
    />
  </div>
</template>

<script setup lang="ts">
/**
 * GenericFile.vue
 *
 * File upload component for PDFs (used by Patterns).
 * Accepts either a single file path string or an array of file paths.
 * Displays a PDF icon with filename / count instead of an image preview.
 *
 * @emits update:file - Emits the selected File object (or undefined on delete)
 */

import { computed, ref, watch } from 'vue';
import type { QFile } from 'quasar';

/** The v-model binding – stores file path(s) as string or string array */
const modelValue = defineModel<string | string[] | null>();

const props = defineProps<{
  readonly?: boolean;
  thumpnail?: boolean;
}>();

const emit = defineEmits<{
  'update:file': [data: File | undefined];
}>();

const fileInputRef = ref<QFile>();
const pdfFile = ref<File>();
const localFile = ref<File>();
const fileName = ref<string | null>(null);

/** Whether the model currently holds any paths (single string or array) */
const hasPaths = computed(() => {
  if (!modelValue.value) return false;
  if (Array.isArray(modelValue.value)) return modelValue.value.length > 0;
  return true;
});

/** Display text: filename for uploaded, count for existing, or prompt */
const displayText = computed(() => {
  if (fileName.value) return fileName.value;
  if (Array.isArray(modelValue.value) && modelValue.value.length > 0) {
    return `${modelValue.value.length} PDF(s)`;
  }
  if (typeof modelValue.value === 'string' && modelValue.value) {
    return modelValue.value.split('/').pop() || modelValue.value;
  }
  return 'PDF auswählen';
});

const triggerUpload = () => {
  if (props.readonly) return;
  fileInputRef.value?.pickFiles();
};

const updateFile = (file: File) => {
  localFile.value = file;
  fileName.value = file.name;
};

const deleteFile = () => {
  localFile.value = undefined;
  pdfFile.value = undefined as unknown as File;
  fileName.value = null;
  if (modelValue.value) {
    modelValue.value = null;
  }
  emit('update:file', undefined);
};

watch(pdfFile, (newVal) => {
  if (newVal) {
    emit('update:file', newVal);
  }
});
</script>

<style scoped>
.thumpnail-input {
  width: 150px;
  height: 150px;
}
.thumpnail {
  width: 100px;
  height: 100px;
}
</style>
