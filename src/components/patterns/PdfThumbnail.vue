<template>
  <!--
    PdfThumbnail.vue – PDF thumbnail preview.

    Android's system WebView cannot render PDFs inside `<object>`/`<embed>`, so a
    real raster thumbnail (first page) is generated at upload time and stored next
    to the PDF (`<uuid>.thumb.png`). This component shows that PNG and falls back to
    a PDF icon when no thumbnail is available.
  -->
  <div
    class="pdf-thumbnail border-radius-left column items-center justify-center bg-grey-3"
    style="width: 100px; height: 100px; cursor: pointer; overflow: hidden; position: relative"
    @click.stop="filePath && $emit('preview', filePath)"
  >
    <q-img
      v-if="thumbUrl && !showFallback"
      :key="pdfThumbnailVersion"
      :src="thumbUrl"
      width="100px"
      height="100px"
      fit="cover"
    >
      <template v-slot:error>
        <div class="fallback-icon column items-center justify-center full-height">
          <q-icon name="picture_as_pdf" size="40px" :color="hasFiles ? 'red' : 'grey-5'" />
        </div>
      </template>
    </q-img>

    <!-- Fallback: PDF icon when no thumbnail exists -->
    <div v-else class="fallback-icon column items-center justify-center full-height">
      <q-icon name="picture_as_pdf" size="40px" :color="hasFiles ? 'red' : 'grey-5'" />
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
 * Displays a small PDF thumbnail (generated PNG) in pattern cards.
 * @emits preview - Emitted on click, with the PDF path as payload
 */
import { computed, ref, watch } from 'vue';
import { convertFileSrc } from '@tauri-apps/api/core';
import { pdfThumbnailPath } from 'src/utils';
import { pdfThumbnailVersion } from 'src/stores/pdfThumbnails';

const props = withDefaults(
  defineProps<{
    filePath: string | null;
    fileCount?: number;
  }>(),
  {
    filePath: null,
    fileCount: 0,
  },
);

defineEmits<{
  preview: [path: string];
}>();

const showFallback = ref(false);

const thumbUrl = computed(() => {
  const thumb = pdfThumbnailPath(props.filePath);
  return thumb ? convertFileSrc(thumb) : null;
});

const hasFiles = computed(() => !!props.filePath);

watch(
  () => props.filePath,
  () => {
    showFallback.value = false;
  },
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
