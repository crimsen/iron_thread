<template>
  <!--
    PdfThumbnail.vue – PDF thumbnail preview component.

    Renders a small preview of the first page of a PDF file using an <object> tag.
    Falls back to a PDF icon if the preview cannot be loaded.
    Uses Tauri's convertFileSrc to translate a local file path into a webview-compatible URL.
  -->
  <div
    class="pdf-thumbnail border-radius-left column items-center justify-center bg-grey-3"
    style="width: 100px; height: 100px; cursor: pointer; overflow: hidden; position: relative"
    @click="filePath && $emit('preview', filePath)"
  >
    <!-- PDF preview via <object> – shows first page if browser supports it -->
    <object
      v-if="filePath"
      :data="pdfUrl"
      type="application/pdf"
      width="100"
      height="100"
      style="pointer-events: none"
      @error="showFallback = true"
    >
      <!-- Fallback: PDF icon when object fails (no PDF viewer, etc.) -->
      <div class="fallback-icon column items-center justify-center full-height">
        <q-icon name="picture_as_pdf" size="40px" :color="hasFiles ? 'red' : 'grey-5'" />
      </div>
    </object>

    <!-- Loading spinner while the PDF loads -->
    <div v-if="loading" class="absolute-center">
      <q-spinner size="24px" color="primary" />
    </div>

    <!-- File count badge -->
    <div
      v-if="fileCount > 1"
      class="absolute-bottom-right text-caption bg-primary text-white q-px-xs"
      style="border-radius: 4px 0 0 0; font-size: 10px; line-height: 1.4"
    >
      +{{ fileCount - 1 }}
    </div>
  </div>
</template>

<script setup lang="ts">
/**
 * @file PdfThumbnail.vue
 *
 * Displays a small PDF thumbnail preview in pattern cards.
 * Uses Tauri's asset protocol to serve the PDF from the local filesystem.
 *
 * @emits preview - Emitted when the thumbnail is clicked, with the file path as payload
 */
import { computed, ref, watch } from 'vue';
import { convertFileSrc } from '@tauri-apps/api/core';

const props = withDefaults(defineProps<{
  /** Absolute path to the PDF file on disk */
  filePath: string | null;
  /** Total number of PDF files (for showing "+N" badge) */
  fileCount?: number;
}>(), {
  filePath: null as string | null,
  fileCount: 0,
});

defineEmits<{
  preview: [path: string];
}>();

const showFallback = ref(false);
const loading = ref(true);
const hasFiles = computed(() => !!props.filePath);

/**
 * Convert the local file path to a webview URL via Tauri's asset protocol.
 * This allows <object> and other HTML elements to load local files.
 */
const pdfUrl = computed(() => {
  if (props.filePath) {
    return convertFileSrc(props.filePath);
  }
  return '';
});

// Hide loading spinner once the object tag has a chance to load
watch(
  () => props.filePath,
  () => {
    loading.value = true;
    showFallback.value = false;
    // Give the object tag time to load
    setTimeout(() => {
      loading.value = false;
    }, 1000);
  },
  { immediate: true },
);
</script>

<style scoped>
.pdf-thumbnail:hover {
  opacity: 0.85;
}
.fallback-icon {
  width: 100%;
  height: 100%;
}
</style>