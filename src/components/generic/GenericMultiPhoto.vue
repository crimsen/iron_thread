<template>
  <div class="column items-center q-gutter-sm" style="width: 100%">
    <!-- Gallery grid of all photos -->
    <div v-if="displayPaths.length > 0" class="row q-gutter-xs justify-center" style="width: 100%">
      <div
        v-for="(photo, index) in displayPaths"
        :key="index"
        class="relative-position"
        style="width: 80px; height: 80px"
      >
        <q-img
          :src="photo.displayUrl"
          style="width: 80px; height: 80px; object-fit: cover"
          class="border-radius-all cursor-pointer"
          @click="emit('select', index)"
        />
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
    </div>

    <!-- Placeholder when no photos -->
    <div v-else class="text-caption text-grey q-pa-md">
      Keine Fotos vorhanden
    </div>

    <!-- Add new photo button -->
    <q-btn
      v-if="!readonly"
      icon="add_a_photo"
      label="Foto hinzufügen"
      class="glass-btn glass-bg-primary glass-text border-radius-all q-mt-sm"
      @click="triggerUpload"
    />

    <!-- Hidden file input -->
    <q-file
      v-if="!readonly"
      ref="fileInputRef"
      accept="image/*"
      v-model="newFile"
      capture="environment"
      v-show="false"
      @update:model-value="onNewFileSelected"
    />
  </div>
</template>

<script setup lang="ts">
/**
 * GenericMultiPhoto - Gallery component for managing multiple photos.
 *
 * Manages existing photos (via modelValue = string[] of paths) and new photo uploads.
 * New photos are converted to base64 immediately and emitted to the parent.
 *
 * Props:
 * - modelValue: string[] - List of photo paths (existing photos on disk)
 * - readonly: boolean - If true, hides add/delete buttons
 *
 * Emits:
 * - update:modelValue: string[] - Updated list of photo paths (after delete)
 * - update:base64: string[] - Array of base64-encoded new photo data
 * - select: number - When a photo is clicked (index)
 */
import { computed, ref } from 'vue';
import type { QFile } from 'quasar';
import { convertFileSrc } from '@tauri-apps/api/core';

/** Internal type representing a photo in the gallery. */
interface GalleryPhoto {
  /** Display URL (Tauri file path or data:image URL) */
  displayUrl: string;
  /** Whether this is a newly added photo */
  isNew: boolean;
}

const modelValue = defineModel<string[]>({ required: true });

const props = defineProps<{
  readonly?: boolean;
}>();

const emit = defineEmits<{
  'update:base64': [base64Array: string[]];
  'select': [index: number];
}>();

const fileInputRef = ref<QFile | null>(null);
const newFile = ref<File | null>(null);

/** Base64-encoded data for newly uploaded photos (without data:image/... prefix). */
const pendingBase64 = ref<string[]>([]);
/** Paths of existing photos that the user has marked for deletion. */
const pendingDeletions = ref<string[]>([]);

/**
 * Combined list of paths (minus deleted ones) and previews for new files.
 */
const displayPaths = computed<GalleryPhoto[]>(() => {
  const photos: GalleryPhoto[] = [];
  const existingPaths = modelValue.value.filter(p => !pendingDeletions.value.includes(p));
  for (const p of existingPaths) {
    photos.push({ displayUrl: convertFileSrc(p), isNew: false });
  }
  for (const base64 of pendingBase64.value) {
    photos.push({ displayUrl: `data:image/png;base64,${base64}`, isNew: true });
  }
  return photos;
});

/** Open the file picker dialog. */
const triggerUpload = () => {
  fileInputRef.value?.pickFiles();
};

/** Convert a File to base64 string (without prefix). */
const fileToBase64 = (file: File): Promise<string> => {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.readAsDataURL(file);
    reader.onload = () => {
      const result = reader.result as string | null;
      resolve(result ? (result.split(',')[1] ?? '') : '');
    };
    reader.onerror = reject;
  });
};

/**
 * Handle new file selection: convert to base64, store, and emit.
 */
const onNewFileSelected = async (file: File) => {
  if (!file) return;
  try {
    const base64 = await fileToBase64(file);
    pendingBase64.value.push(base64);
    emit('update:base64', [...pendingBase64.value]);
  } catch (e) {
    console.error('Fehler beim Konvertieren des Fotos:', e);
  }
};

/**
 * Remove a photo by its display index.
 * Updates modelValue (for existing photos) or pending arrays (for new photos).
 */
const removePhoto = (index: number) => {
  const photo = displayPaths.value[index];
  if (!photo) return;

  if (photo.isNew) {
    const existingCount = modelValue.value.filter(p => !pendingDeletions.value.includes(p)).length;
    const newIndex = index - existingCount;
    if (newIndex >= 0 && newIndex < pendingBase64.value.length) {
      pendingBase64.value.splice(newIndex, 1);
    }
  } else {
    const existingPaths = modelValue.value.filter(p => !pendingDeletions.value.includes(p));
    const targetPath = existingPaths[index];
    if (targetPath) {
      pendingDeletions.value.push(targetPath);
      // Update modelValue to exclude this path
      modelValue.value = modelValue.value.filter(p => !pendingDeletions.value.includes(p));
    }
  }

  // Re-emit updated base64 array
  emit('update:base64', [...pendingBase64.value]);
};
</script>
