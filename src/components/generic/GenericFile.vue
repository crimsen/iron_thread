<template>
  <div class="column" style="width: 100%">
    <!-- List of PDFs: existing (modelValue) + newly added (newPaths) -->
    <q-list v-if="items.length > 0" dense class="glass border-radius-all" style="width: 100%">
      <q-item v-for="item in items" :key="item.path">
        <q-item-section avatar>
          <q-avatar rounded size="40px" @click="openPreview(item.path)">
            <q-img
              v-if="thumbUrl(item.path)"
              :key="pdfThumbnailVersion"
              :src="thumbUrl(item.path)!"
              fit="cover"
            >
              <template v-slot:error>
                <q-icon name="picture_as_pdf" size="22px" color="red" />
              </template>
            </q-img>
            <q-icon v-else name="picture_as_pdf" size="22px" color="red" />
          </q-avatar>
        </q-item-section>

        <!-- Tapping the row opens the in-app preview (see openPreview) -->
        <q-item-section @click="openPreview(item.path)">
          <!-- Inline rename: Enter/blur/confirm saves, Escape cancels. -->
          <q-input
            v-if="renamingPath === item.path"
            v-model="renameDraft"
            class="rename-input"
            dense
            autofocus
            @click.stop
            @keyup.enter="commitRename"
            @keyup.escape="cancelRename"
            @blur="commitRename"
          />
          <q-item-label v-else lines="1">{{ displayName(item.path) }}</q-item-label>
        </q-item-section>

        <!-- Hand the PDF to the system (viewer/share sheet) -->
        <q-item-section side>
          <div class="row items-center q-gutter-xs">
            <q-btn
              flat
              dense
              round
              size="sm"
              icon="open_in_new"
              :aria-label="isDesktop ? t('fileActions.open') : t('fabrics.download')"
              @click.stop="openPdf(item.path)"
            >
              <q-tooltip>
                {{ isDesktop ? t('fileActions.open') : t('fabrics.download') }}
              </q-tooltip>
            </q-btn>
            <q-btn
              v-if="isDesktop && modelValue.includes(item.path)"
              flat
              dense
              round
              size="sm"
              icon="save_alt"
              :aria-label="t('fileActions.saveCopy')"
              @click.stop="saveCopy(item.path)"
            >
              <q-tooltip>{{ t('fileActions.saveCopy') }}</q-tooltip>
            </q-btn>
            <q-btn
              v-if="!readonly"
              flat
              dense
              round
              size="sm"
              :icon="item.path === mainPath ? 'star' : 'star_border'"
              :color="item.path === mainPath ? 'primary' : undefined"
              @click.stop="setMain(item.path)"
            >
              <q-tooltip>
                {{ item.path === mainPath ? t('patterns.mainPdf') : t('patterns.setAsMain') }}
              </q-tooltip>
            </q-btn>
            <q-btn
              v-if="!readonly"
              flat
              dense
              round
              size="sm"
              icon="edit"
              @click.stop="startRename(item.path)"
            >
              <q-tooltip>{{ t('patterns.renamePdf') }}</q-tooltip>
            </q-btn>
            <q-btn
              v-if="!readonly"
              flat
              dense
              round
              size="sm"
              icon="delete"
              color="negative"
              @click.stop="remove(item.path)"
            >
              <q-tooltip>{{ t('patterns.deletePdf') }}</q-tooltip>
            </q-btn>
          </div>
        </q-item-section>
      </q-item>
    </q-list>

    <!-- Empty state -->
    <div v-else class="text-caption text-muted q-pa-md">{{ t('patterns.pdfsEmpty') }}</div>

    <!-- Spinner while PDFs are written and their thumbnails rendered -->
    <div v-if="processing" class="row items-center q-gutter-sm q-pa-sm">
      <q-spinner-dots size="28px" color="primary" />
    </div>

    <!-- Add PDFs -->
    <q-btn
      v-if="!readonly"
      class="glass-btn glass-text border-radius-all self-start q-mt-sm"
      icon="picture_as_pdf"
      :label="t('patterns.addPdf')"
      @click="triggerUpload"
    />

    <!-- Import a PDF from a public link -->
    <div v-if="!readonly" class="row items-center q-gutter-sm q-mt-sm" style="width: 100%">
      <q-input
        v-model="importUrl"
        class="glass border-radius-all col"
        dense
        outlined
        :disable="processing"
        :label="t('patterns.importUrlLabel')"
        :placeholder="t('patterns.importUrlPlaceholder')"
      />
      <q-btn
        class="glass-btn glass-text border-radius-all"
        icon="download"
        :label="t('patterns.importUrlButton')"
        :disable="processing || !importUrl.trim()"
        @click="importFromUrl"
      />
    </div>

    <!-- Hidden file input accepting multiple PDFs -->
    <q-file
      v-if="!readonly"
      ref="fileInputRef"
      v-model="pdfFile"
      accept="application/pdf,.pdf"
      multiple
      v-show="false"
      @update:modelValue="updateFiles"
    />

    <!-- In-app preview of a single PDF (works for every file in the list) -->
    <PdfPreview v-model="showPreview" :filePath="previewPath" />
  </div>
</template>

<script setup lang="ts">
/**
 * GenericFile.vue
 *
 * Multi-PDF manager for patterns (used by the pattern dialog).
 *
 * - `modelValue` holds the **existing** absolute PDF paths (the keep-list).
 *   Deleting a row filters it.
 * - `newPaths` holds PDFs added in this dialog session (already written to disk).
 * - `mainPath` holds the chosen main PDF path (existing or new).
 * - `names` holds the display name per absolute path (the stored file stays
 *   `<uuid>.pdf`); a missing/blank name falls back to the file name.
 *
 * A picked PDF is written to disk and its thumbnail rendered **at selection time**
 * (a spinner is shown), so saving only writes the DB record and stays fast.
 * No base64 over IPC: files are streamed to disk by `savePdfToDisk`.
 *
 * Tapping a row opens the in-app preview ({@link PdfPreview}); the `open_in_new`
 * action hands the file to the system viewer/share sheet instead.
 *
 * @emits update:paths - The newly written PDF paths (already on disk)
 * @emits update:main - The chosen main PDF path, or null
 * @emits update:names - The display names, keyed by absolute path
 * @emits update:processing - Whether PDFs are currently being written/rendered
 */
import { computed, onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { Notify, useQuasar, type QFile } from 'quasar';
import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { openPath } from '@tauri-apps/plugin-opener';
import PdfPreview from 'src/components/patterns/PdfPreview.vue';
import { pdfThumbnailVersion } from 'src/stores/pdfThumbnails';
import { isNativeDesktop } from 'src/utils/nativeDesktop';
import {
  ensurePdfThumbnail,
  generatePdfThumbnail,
  importPdfFromUrl,
  pdfThumbnailPath,
  savePdfToDisk,
  shareFile,
} from 'src/utils';

const { t } = useI18n();
const $q = useQuasar();
const isDesktop = isNativeDesktop();

/** Existing absolute PDF paths (the keep-list). */
const modelValue = defineModel<string[]>({ required: true });

/** Display names, keyed by absolute path (the `update:names` model). */
const names = defineModel<Record<string, string> | null>('names', {
  default: () => ({}),
});

const props = defineProps<{
  readonly?: boolean;
  /** PDF paths received from an OS handoff, seeded into `newPaths` once on open. */
  initialNewPaths?: string[] | undefined;
  /** Original names for the handed-over paths (absolute path → name). */
  initialNames?: Record<string, string> | undefined;
}>();

const emit = defineEmits<{
  'update:paths': [paths: string[]];
  'update:main': [path: string | null];
  'update:processing': [processing: boolean];
}>();

const fileInputRef = ref<QFile>();
/** Bound to the hidden q-file; cleared after processing so re-picking works. */
const pdfFile = ref<File[] | null>(null);
/** Newly written PDF paths, not yet persisted to the backend. */
const newPaths = ref<string[]>([]);
/** Absolute path of the chosen main PDF (existing or new). */
const mainPath = ref<string | null>(null);
/** True while picked PDFs are written to disk and their thumbnails rendered. */
const processing = ref(false);
/** Whether the in-app PDF preview dialog is open. */
const showPreview = ref(false);
/** PDF currently shown in the preview. */
const previewPath = ref<string | null>(null);
/** URL bound to the "import from link" field. */
const importUrl = ref('');
/** Path of the row whose name is currently being edited, or null. */
const renamingPath = ref<string | null>(null);
/** Working text of the inline rename input. */
const renameDraft = ref('');

/** Combined list of existing paths, then newly added paths. */
const items = computed(() => [
  ...modelValue.value.map((path) => ({ path })),
  ...newPaths.value.map((path) => ({ path })),
]);

/** Filename for display. */
const baseName = (path: string): string => path.split('/').pop() || path;

/** Shown row label: the stored display name, or the file name when absent/blank. */
const displayName = (path: string): string => {
  const name = names.value?.[path]?.trim();
  return name ? name : baseName(path);
};

/** Store (or clear, when blank) a row's display name and emit the map upward. */
const setDisplayName = (path: string, name: string) => {
  const current = names.value ?? {};
  names.value = { ...current, [path]: name.trim() };
};

/** Open the inline rename input for a row, prefilled with its current label. */
const startRename = (path: string) => {
  renamingPath.value = path;
  renameDraft.value = names.value?.[path] ?? baseName(path);
};

/** Save the inline rename (Enter/blur/confirm). A blank name clears it. */
const commitRename = () => {
  const path = renamingPath.value;
  if (!path) return;
  setDisplayName(path, renameDraft.value);
  renamingPath.value = null;
};

/** Discard the inline rename (Escape). */
const cancelRename = () => {
  renamingPath.value = null;
};

/** Webview URL for a PDF's generated thumbnail, or null when unavailable. */
const thumbUrl = (path: string): string | null => {
  const thumb = pdfThumbnailPath(path);
  return thumb ? convertFileSrc(thumb) : null;
};

/** Open the PDF in the system's default application (viewer / share sheet). */
const openPdf = async (path: string) => {
  if (!isDesktop) {
    await shareFile(path);
    return;
  }
  try {
    await openPath(path);
  } catch {
    Notify.create({ type: 'negative', message: t('fileActions.openFailed') });
  }
};

const saveCopy = async (source: string) => {
  if (!isDesktop || !modelValue.value.includes(source)) return;
  try {
    const savedPath = await invoke<string | null>('save_media_copy', {
      source,
      suggestedName: displayName(source),
    });
    if (savedPath) Notify.create({ type: 'positive', message: t('fileActions.saved') });
  } catch {
    Notify.create({ type: 'negative', message: t('fileActions.saveFailed') });
  }
};

/**
 * Show a PDF inside the app. Every file in the list can be previewed this way;
 * the separate `openPdf` action still hands it to the system.
 */
const openPreview = (path: string) => {
  previewPath.value = path;
  showPreview.value = true;
};

const triggerUpload = () => {
  if (props.readonly) return;
  fileInputRef.value?.pickFiles();
};

const setProcessing = (value: boolean) => {
  processing.value = value;
  emit('update:processing', value);
};

/**
 * Render a freshly written PDF's thumbnail, add it to the new paths and emit the
 * updated list. Shared by the file picker and the URL import.
 */
const addPath = async (path: string, name?: string) => {
  await generatePdfThumbnail(path);
  newPaths.value.push(path);
  if (name?.trim()) setDisplayName(path, name);
  emit('update:paths', [...newPaths.value]);
  syncMain();
};

/**
 * Write each picked PDF to disk and render its thumbnail right away, then emit the
 * resulting paths. Saving only links the files, so the heavy work happens once here.
 */
const updateFiles = async (files: File | File[] | null | undefined) => {
  const list = Array.isArray(files) ? files : files ? [files] : [];
  if (list.length === 0) return;
  setProcessing(true);
  try {
    for (const file of list) {
      await addPath(await savePdfToDisk(file), file.name);
    }
  } finally {
    pdfFile.value = null;
    setProcessing(false);
  }
};

/** Backend error code → i18n key. */
const IMPORT_ERROR_KEYS: Record<string, string> = {
  invalid_url: 'patterns.importErrorInvalidUrl',
  download_failed: 'patterns.importErrorDownloadFailed',
  not_pdf: 'patterns.importErrorNotPdf',
  too_large: 'patterns.importErrorTooLarge',
  save_failed: 'patterns.importErrorSaveFailed',
};

/**
 * Import a PDF from the entered URL. On success it is stored and thumbnailed like a
 * picked file; failures show a friendly message, never the raw code, URL or error.
 */
const importFromUrl = async () => {
  const url = importUrl.value.trim();
  if (!url || processing.value) return;
  setProcessing(true);
  try {
    const imported = await importPdfFromUrl(url);
    await addPath(imported.path, imported.name ?? undefined);
    importUrl.value = '';
  } catch (e) {
    const key = typeof e === 'string' ? IMPORT_ERROR_KEYS[e] : undefined;
    $q.notify({ type: 'negative', message: t(key ?? 'patterns.importError') });
  } finally {
    setProcessing(false);
  }
};

const remove = (path: string) => {
  if (newPaths.value.includes(path)) {
    newPaths.value = newPaths.value.filter((p) => p !== path);
    emit('update:paths', [...newPaths.value]);
  } else {
    modelValue.value = modelValue.value.filter((p) => p !== path);
  }
  syncMain();
};

const setMain = (path: string) => {
  mainPath.value = path;
  emit('update:main', path);
};

/** Default main = first item; fall back to the new first when the current main is gone. */
const syncMain = () => {
  const first = items.value[0]?.path ?? null;
  if (!mainPath.value || !items.value.some((i) => i.path === mainPath.value)) {
    mainPath.value = first;
    emit('update:main', first);
  }
};

// Default the main PDF to the first item once the list is known.
watch(items, syncMain, { immediate: true });

/**
 * Seed PDFs received from an OS handoff into `newPaths` (once each), so the regular
 * save links them. Reuses {@link addPath} (thumbnail + emit) and keeps the
 * handed-over original name when one was provided.
 */
watch(
  () => props.initialNewPaths,
  async (paths) => {
    for (const path of paths ?? []) {
      if (!newPaths.value.includes(path)) await addPath(path, props.initialNames?.[path]);
    }
  },
  { immediate: true },
);

// Heal missing thumbnails of the listed PDFs (existing paths; new ones are rendered
// on add). Sequential so several PDFs are not rendered at once; the pattern card may
// overlap harmlessly thanks to the once-per-session guard.
onMounted(async () => {
  for (const { path } of items.value) await ensurePdfThumbnail(path);
});
</script>
