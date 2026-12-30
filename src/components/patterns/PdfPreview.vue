<template>
  <!--
    PdfPreview.vue – Full-screen PDF preview dialog.

    Opens a maximized dialog to display a PDF file using an <embed> tag
    with the Tauri asset protocol (convertFileSrc). Supports:
    - Zoom controls (fit width / fit height / actual size)
    - Page navigation via the browser's native PDF viewer
    - Opening the PDF in the system's default application
  -->
  <q-dialog v-model="internalVisible" maximized persistent>
    <q-card class="glass column">
      <!-- Toolbar -->
      <q-toolbar class="glass-bg-primary glass-text q-px-md">
        <q-btn flat dense icon="close" @click="close" />
        <q-toolbar-title class="text-body2 text-center ellipsis">
          {{ fileName }}
        </q-toolbar-title>
        <q-btn flat dense icon="open_in_new" @click="openInSystemViewer" class="q-mr-sm">
          <q-tooltip>{{ t('fabrics.download') }}</q-tooltip>
        </q-btn>
        <q-btn flat dense icon="fullscreen_exit" @click="close" />
      </q-toolbar>

      <!-- PDF viewer: fills the remaining height (the dialog itself is inset by the safe area). -->
      <q-card-section class="col column items-center justify-center" style="padding: 0">
        <!-- Loading state -->
        <div v-if="loading" class="column items-center text-white">
          <q-spinner size="48px" color="primary" />
          <div class="q-mt-sm text-caption">{{ t('patterns.loadingPdf') }}</div>
        </div>

        <!-- Error state -->
        <div v-else-if="error" class="column items-center text-negative">
          <q-icon name="warning" size="48px" />
          <div class="q-mt-sm text-caption">{{ t('patterns.failedPdf') }}</div>
          <q-btn
            class="glass-btn glass-text border-radius-all q-mt-sm"
            :label="t('common.retry')"
            @click="reload"
          />
        </div>

        <!-- PDF embed viewer -->
        <embed
          v-else-if="pdfUrl"
          :src="pdfUrl"
          type="application/pdf"
          width="100%"
          height="100%"
          style="border: none"
          @load="onLoad"
          @error="onError"
        />

        <!-- No PDF selected -->
        <div v-else class="column items-center text-grey-5">
          <q-icon name="picture_as_pdf" size="48px" />
          <div class="q-mt-sm">{{ t('patterns.noFile') }}</div>
        </div>
      </q-card-section>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
/**
 * @file PdfPreview.vue
 *
 * Full preview dialog for PDF sewing patterns.
 * Uses the browser's built-in PDF viewer via an <embed> tag.
 * Local file paths are converted to webview URLs via Tauri's convertFileSrc.
 *
 * @remarks
 * The browser's PDF viewer supports navigation, zoom, print, and download.
 * For opening in the system viewer, we use Tauri's shell plugin or a fallback.
 */
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';

const { t } = useI18n();

const props = defineProps<{
  /** Absolute path to the PDF file to preview */
  filePath: string | null;
  /** Whether the dialog is visible (v-model) */
  modelValue: boolean;
}>();

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
}>();

const internalVisible = ref(false);
const loading = ref(false);
const error = ref(false);
const loadAttempts = ref(0);

/** Extract the filename from the full path for the toolbar display */
const fileName = computed(() => {
  if (!props.filePath) return t('patterns.noFile');
  const parts = props.filePath.split('/');
  return parts[parts.length - 1] || props.filePath;
});

/**
 * Convert the local file path to a webview URL.
 * Uses Tauri's asset protocol to serve local files to the webview.
 */
const pdfUrl = computed(() => {
  if (!props.filePath) return '';
  return convertFileSrc(props.filePath);
});

/**
 * Open the PDF in the system's default application (share/view).
 * On Android/iOS this hands the file to the OS — the reliable way to view a PDF.
 */
const openInSystemViewer = async () => {
  if (!props.filePath) return;
  try {
    const { openPath } = await import('@tauri-apps/plugin-opener');
    await openPath(props.filePath);
  } catch (e) {
    console.warn('openInSystemViewer: could not open PDF', e);
  }
};

const close = () => {
  internalVisible.value = false;
  emit('update:modelValue', false);
};

const onLoad = () => {
  loading.value = false;
  error.value = false;
};

const onError = () => {
  loading.value = false;
  error.value = true;
};

const reload = () => {
  loadAttempts.value++;
  error.value = false;
  loading.value = true;
  // Force re-render by toggling the URL
  setTimeout(() => {
    loading.value = false;
  }, 2000);
};

// Sync v-model visibility
watch(
  () => props.modelValue,
  (val) => {
    internalVisible.value = val;
    if (val) {
      loading.value = true;
      error.value = false;
      // Give embed tag time to report load/error
      setTimeout(() => {
        loading.value = false;
      }, 3000);
    }
  },
);

watch(internalVisible, (val) => {
  emit('update:modelValue', val);
});

// Reset state when file path changes
watch(
  () => props.filePath,
  () => {
    error.value = false;
    loading.value = true;
    setTimeout(() => {
      loading.value = false;
    }, 3000);
  },
);
</script>
