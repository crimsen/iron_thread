<template>
  <div class="column items-center q-gutter-sm" style="width: 100%">
    <!-- Gallery grid of all photos -->
    <div v-if="displayPhotos.length > 0" class="row q-gutter-xs justify-center" style="width: 100%">
      <div
        v-for="(photo, index) in displayPhotos"
        :key="index"
        class="relative-position"
        style="width: 80px; height: 80px"
      >
        <q-img
          :src="photo.url"
          style="width: 80px; height: 80px; object-fit: cover"
          class="border-radius-all cursor-pointer"
          @click="emit('select', index)"
        />
        <!-- Existing originals keep the mobile share action. -->
        <q-btn
          v-if="photo.path && !isDesktop"
          class="glass-btn absolute-top-left"
          icon="share"
          round
          size="xs"
          style="z-index: 999; pointer-events: auto; top: -6px; left: -6px"
          @click.stop="shareOriginal(photo.path)"
        >
          <q-tooltip>{{ t('fabrics.download') }}</q-tooltip>
        </q-btn>
        <q-btn
          v-if="photo.kind === 'existing' && isDesktop"
          class="glass-btn absolute-top-left"
          icon="open_in_new"
          round
          size="xs"
          :aria-label="t('fileActions.open')"
          style="z-index: 999; pointer-events: auto; top: -6px; left: -6px"
          @click.stop="openOriginal(photo.path)"
        >
          <q-tooltip>{{ t('fileActions.open') }}</q-tooltip>
        </q-btn>
        <q-btn
          v-if="photo.kind === 'existing' && isDesktop"
          class="glass-btn absolute-bottom-left"
          icon="save_alt"
          round
          size="xs"
          :aria-label="t('fileActions.saveCopy')"
          style="z-index: 999; pointer-events: auto; bottom: -6px; left: -6px"
          @click.stop="saveCopy(photo.path)"
        >
          <q-tooltip>{{ t('fileActions.saveCopy') }}</q-tooltip>
        </q-btn>
        <!-- Delete button per photo -->
        <q-btn
          v-if="!readonly"
          class="glass-btn glass-bg-negative absolute-top-right"
          icon="delete"
          round
          size="xs"
          style="z-index: 999; pointer-events: auto; top: -6px; right: -6px"
          @click.stop="removePhoto(index)"
        />
      </div>
      <!-- Spinner tile while a photo is being stored/downscaled -->
      <div
        v-if="processing"
        class="relative-position column items-center justify-center"
        style="width: 80px; height: 80px"
      >
        <q-spinner-dots size="32px" color="primary" />
      </div>
    </div>

    <!-- Placeholder when no photos -->
    <div v-else class="text-caption text-muted q-pa-md">{{ t('projects.photosEmpty') }}</div>

    <!-- Capture actions: native camera or gallery -->
    <div v-if="!readonly" class="column items-center q-gutter-xs q-mt-sm">
      <q-btn
        icon="photo_camera"
        :label="t('fabrics.takePhoto')"
        class="glass-btn glass-bg-primary glass-text border-radius-all"
        @click="triggerTakePhoto"
      />
      <q-btn
        icon="photo_library"
        :label="t('fabrics.fromGallery')"
        class="glass-btn glass-text border-radius-all"
        @click="triggerGallery"
      />
    </div>

    <!-- Hidden file inputs (fallbacks for the native camera / gallery) -->
    <q-file
      v-if="!readonly"
      ref="cameraInputRef"
      accept="image/*"
      v-model="pickedFile"
      capture="environment"
      style="position: fixed; left: -10000px; top: 0; width: 1px; height: 1px; opacity: 0"
    />
    <q-file
      v-if="!readonly"
      ref="galleryInputRef"
      accept="image/*"
      v-model="pickedFile"
      style="position: fixed; left: -10000px; top: 0; width: 1px; height: 1px; opacity: 0"
    />
  </div>
</template>

<script setup lang="ts">
/**
 * GenericMultiPhoto - Gallery component for managing multiple photos.
 *
 * - `modelValue` holds the **original** photo paths (identity/removal).
 * - `previewPaths` holds the downscaled preview paths used for display.
 * - New photos come either from the **native camera** (already on disk, emitted via
 *   `update:paths`) or from the gallery (Files previewed via object URL, emitted via
 *   `update:files`). No base64.
 */
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import type { QFile } from 'quasar';
import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { openPath } from '@tauri-apps/plugin-opener';
import { Notify } from 'quasar';
import { pickImageToDisk, shareFile, takePhotoToDisk } from 'src/utils';
import { isNativeDesktop, isNativeMobile } from 'src/utils/nativeDesktop';

const { t } = useI18n();
const isDesktop = isNativeDesktop();
/** Native camera/gallery plugins exist only in the Tauri mobile app. */
const useNativePicker = isNativeMobile();

const modelValue = defineModel<string[]>({ required: true });

const props = withDefaults(
  defineProps<{
    readonly?: boolean;
    /** Display paths (previews), parallel to `modelValue`. Falls back to the originals. */
    previewPaths?: string[];
    /** Subdir under the app data dir where natively captured photos are stored. */
    subdir?: string;
  }>(),
  { subdir: 'project' },
);

const emit = defineEmits<{
  'update:files': [files: File[]];
  'update:paths': [paths: string[]];
  'update:processing': [processing: boolean];
  select: [index: number];
}>();

const cameraInputRef = ref<QFile | null>(null);
const galleryInputRef = ref<QFile | null>(null);
const pickedFile = ref<File | null>(null);

/** Natively captured photos (already stored under the app data dir). */
const capturedPaths = ref<string[]>([]);
/** Newly picked gallery files not yet saved, with their local preview URLs. */
const newFiles = ref<{ file: File; url: string }[]>([]);

/** True while a captured/picked photo is being stored and downscaled. */
const processing = ref(false);
const setProcessing = (value: boolean) => {
  processing.value = value;
  emit('update:processing', value);
};

/** Combined list of existing photos, captured photos and new-file previews. */
const displayPhotos = computed<
  { url: string; kind: 'existing' | 'captured' | 'new'; path?: string }[]
>(() => {
  const existing = modelValue.value.map((path, index) => ({
    url: convertFileSrc(props.previewPaths?.[index] ?? path),
    kind: 'existing' as const,
    path,
  }));
  const captured = capturedPaths.value.map((path) => ({
    url: convertFileSrc(path),
    kind: 'captured' as const,
    path,
  }));
  const pending = newFiles.value.map((entry) => ({ url: entry.url, kind: 'new' as const }));
  return [...existing, ...captured, ...pending];
});

/** Open the original photo (full quality) in the system viewer. */
const shareOriginal = async (path?: string) => {
  if (!path) return;
  await shareFile(path);
};

const openOriginal = async (path?: string) => {
  if (!isDesktop || !path) return;
  try {
    await openPath(path);
  } catch {
    Notify.create({ type: 'negative', message: t('fileActions.openFailed') });
  }
};

const saveCopy = async (source?: string) => {
  if (!isDesktop || !source) return;
  try {
    const savedPath = await invoke<string | null>('save_media_copy', {
      source,
      suggestedName: source.split(/[\\/]/).pop(),
    });
    if (savedPath) Notify.create({ type: 'positive', message: t('fileActions.saved') });
  } catch {
    Notify.create({ type: 'negative', message: t('fileActions.saveFailed') });
  }
};

const triggerGallery = async () => {
  if (!useNativePicker) {
    // Must open the input synchronously: an await would drop the user activation.
    galleryInputRef.value?.pickFiles();
    return;
  }
  let tempIndex = -1;
  const path = await pickImageToDisk(props.subdir, (temp) => {
    capturedPaths.value.push(temp);
    tempIndex = capturedPaths.value.length - 1;
    emit('update:paths', [...capturedPaths.value]);
    setProcessing(true);
  });
  setProcessing(false);
  if (path) {
    if (tempIndex >= 0) capturedPaths.value[tempIndex] = path;
    else capturedPaths.value.push(path);
    emit('update:paths', [...capturedPaths.value]);
    return;
  }
  if (tempIndex >= 0) {
    capturedPaths.value.splice(tempIndex, 1);
    emit('update:paths', [...capturedPaths.value]);
  }
  galleryInputRef.value?.pickFiles();
};

/** Take a photo with the native camera (falls back to the file input). */
const triggerTakePhoto = async () => {
  if (!useNativePicker) {
    // Must open the input synchronously: an await would drop the user activation.
    cameraInputRef.value?.pickFiles();
    return;
  }
  let tempIndex = -1;
  const path = await takePhotoToDisk(props.subdir, (temp) => {
    capturedPaths.value.push(temp);
    tempIndex = capturedPaths.value.length - 1;
    emit('update:paths', [...capturedPaths.value]);
    setProcessing(true);
  });
  setProcessing(false);
  if (path) {
    if (tempIndex >= 0) capturedPaths.value[tempIndex] = path;
    else capturedPaths.value.push(path);
    emit('update:paths', [...capturedPaths.value]);
    return;
  }
  if (tempIndex >= 0) {
    capturedPaths.value.splice(tempIndex, 1);
    emit('update:paths', [...capturedPaths.value]);
  }
  cameraInputRef.value?.pickFiles();
};

watch(pickedFile, (file) => {
  if (!file) return;
  newFiles.value.push({ file, url: URL.createObjectURL(file) });
  emit(
    'update:files',
    newFiles.value.map((n) => n.file),
  );
  pickedFile.value = null;
});

const removePhoto = (index: number) => {
  const existingCount = modelValue.value.length;
  const capturedCount = capturedPaths.value.length;

  if (index < existingCount) {
    modelValue.value = modelValue.value.filter((_, i) => i !== index);
  } else if (index < existingCount + capturedCount) {
    capturedPaths.value.splice(index - existingCount, 1);
    emit('update:paths', [...capturedPaths.value]);
  } else {
    const newIndex = index - existingCount - capturedCount;
    const entry = newFiles.value[newIndex];
    if (entry) {
      URL.revokeObjectURL(entry.url);
      newFiles.value.splice(newIndex, 1);
      emit(
        'update:files',
        newFiles.value.map((n) => n.file),
      );
    }
  }
};

onBeforeUnmount(() => {
  for (const entry of newFiles.value) {
    URL.revokeObjectURL(entry.url);
  }
});
</script>
