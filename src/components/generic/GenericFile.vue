<template>
  <div class="relative-position self-center" style="width: fit-content">
    <!-- PDF icon display -->
    <div
      :class="`border-radius-all relative-position ${thumpnail ? 'thumpnail' : 'thumpnail-input'} self-center column items-center justify-center bg-grey-2`"
      style="cursor: pointer"
      @click="triggerUpload"
    >
      <q-icon name="picture_as_pdf" size="48px" color="red" />
      <div class="text-caption text-center q-px-sm">
        {{ displayText }}
      </div>
      <!-- Spinner while the PDF is written and its thumbnail rendered. -->
      <q-inner-loading :showing="processing" class="border-radius-all">
        <q-spinner-dots size="32px" color="primary" />
      </q-inner-loading>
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
 * The picked PDF is written to disk and its thumbnail rendered **at selection time**
 * (a spinner covers the box), so saving only writes the DB record and stays fast.
 *
 * @emits update:path - Path of the written PDF (already on disk), or undefined on delete
 * @emits update:processing - Whether the PDF is currently being written/rendered
 */

import { computed, ref } from 'vue';
import type { QFile } from 'quasar';
import { generatePdfThumbnail, savePdfToDisk } from 'src/utils';

/** The v-model binding – stores file path(s) as string or string array */
const modelValue = defineModel<string | string[] | null>();

const props = defineProps<{
  readonly?: boolean;
  thumpnail?: boolean;
}>();

const emit = defineEmits<{
  'update:path': [path: string | undefined];
  'update:processing': [processing: boolean];
}>();

const fileInputRef = ref<QFile>();
const pdfFile = ref<File>();
const localFile = ref<File>();
const fileName = ref<string | null>(null);

/** True while the picked PDF is written to disk and its thumbnail is rendered. */
const processing = ref(false);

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

/**
 * Write the picked PDF to disk and render its thumbnail right away, then emit the
 * resulting path. Saving only links the file, so the heavy work happens once here.
 */
const updateFile = async (file: File | File[] | null | undefined) => {
  if (!(file instanceof File)) return;
  localFile.value = file;
  fileName.value = file.name;
  processing.value = true;
  emit('update:processing', true);
  try {
    const path = await savePdfToDisk(file);
    await generatePdfThumbnail(path);
    emit('update:path', path);
  } finally {
    processing.value = false;
    emit('update:processing', false);
    pdfFile.value = undefined;
  }
};

const deleteFile = () => {
  localFile.value = undefined;
  fileName.value = null;
  pdfFile.value = undefined;
  if (modelValue.value) modelValue.value = null;
  emit('update:path', undefined);
};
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
