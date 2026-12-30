<template>
  <div class="column items-center" style="width: fit-content">
    <!-- Photo frame: sized exactly to the image so overlays sit on the photo. -->
    <div class="photo-frame relative-position">
      <q-img
        :class="`border-radius-all ${thumbnail ? 'thumpnail' : 'thumpnail-input'}`"
        :src="computedImage"
        @click="triggerCamera"
        @error="onImageError"
      />
      <!-- Spinner over the photo while it is being stored/downscaled. -->
      <q-inner-loading :showing="processing" class="border-radius-all">
        <q-spinner-dots size="32px" color="primary" />
      </q-inner-loading>
      <!-- Löschen: nur wenn ein Bild vorhanden ist und nicht schreibgeschützt. -->
      <q-btn
        v-if="computedImage !== placeholderImage && !readonly"
        class="glass-btn glass-bg-negative absolute-top-right"
        icon="delete"
        round
        size="sm"
        style="z-index: 999; pointer-events: auto; top: -6px; right: -6px"
        @click.stop="deleteImage"
      />
      <!-- Original (volle Qualität) teilen/öffnen -->
      <q-btn
        v-if="modelValue && !isDesktop"
        class="glass-btn absolute-top-left"
        icon="share"
        round
        size="sm"
        style="z-index: 999; pointer-events: auto; top: -6px; left: -6px"
        @click.stop="shareOriginal"
      >
        <q-tooltip>{{ t('fabrics.download') }}</q-tooltip>
      </q-btn>
      <slot></slot>
    </div>

    <div
      v-if="modelValue && isDesktop"
      class="row items-center justify-center q-gutter-xs q-mt-sm desktop-media-actions"
    >
      <q-btn
        class="glass-btn glass-text border-radius-all"
        dense
        icon="open_in_new"
        :label="t('fileActions.open')"
        :aria-label="t('fileActions.open')"
        @click.stop="openOriginal"
      />
      <q-btn
        class="glass-btn glass-text border-radius-all"
        dense
        icon="save_alt"
        :label="t('fileActions.saveCopy')"
        :aria-label="t('fileActions.saveCopy')"
        @click.stop="saveCopy"
      />
    </div>

    <!-- Aufnahme-Aktionen: Kamera oder Galerie (klar getrennt) -->
    <div v-if="!readonly" class="column items-center q-mt-sm q-gutter-xs">
      <q-btn
        class="glass-btn glass-bg-primary glass-text border-radius-all"
        icon="photo_camera"
        :label="t('fabrics.takePhoto')"
        @click="triggerTakePhoto"
      />
      <q-btn
        class="glass-btn glass-text border-radius-all"
        icon="photo_library"
        :label="t('fabrics.fromGallery')"
        @click="triggerGallery"
      />
    </div>

    <!-- Versteckter Kamera-Input (erzwingt die Kamera) -->
    <q-file
      v-if="!readonly"
      ref="cameraInputRef"
      accept="image/*"
      v-model="imageFile"
      style="position: fixed; left: -10000px; top: 0; width: 1px; height: 1px; opacity: 0"
      capture="environment"
    />
    <!-- Versteckter Galerie-Input -->
    <q-file
      v-if="!readonly"
      ref="galleryInputRef"
      accept="image/*"
      v-model="imageFile"
      style="position: fixed; left: -10000px; top: 0; width: 1px; height: 1px; opacity: 0"
    />
  </div>
</template>

<script setup lang="ts">
/**
 * @file GenericPhoto.vue
 *
 * Universelle Komponente zum Anzeigen und Aufnehmen/Hochladen eines einzelnen Fotos.
 * Unterstützt:
 * - Anzeige eines bereits gespeicherten Bildes (über modelValue = Dateipfad)
 * - Lokale Vorschau per Object URL sofort nach der Aufnahme/Auswahl
 * - Getrennte Aktionen: „Foto aufnehmen“ (Kamera) und „Aus Galerie wählen“
 * - Löschen und Teilen/Öffnen des Originals
 *
 * @emits update:file – Wird gefeuert, wenn eine neue Datei gewählt oder gelöscht wird.
 */

import { computed, ref, watch, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { openPath } from '@tauri-apps/plugin-opener';
import { Notify, type QFile } from 'quasar';
import { pickImageToDisk, shareFile, takePhotoToDisk } from 'src/utils';
import { isNativeDesktop, isNativeMobile } from 'src/utils/nativeDesktop';

const { t } = useI18n();
const isDesktop = isNativeDesktop();
/** Native camera/gallery plugins exist only in the Tauri mobile app. */
const useNativePicker = isNativeMobile();

const modelValue = defineModel<string | null>();

const props = defineProps<{
  readonly?: boolean;
  thumbnail?: boolean;
  /**
   * Downscaled display path for the stored original (`fotoPreviewPath`). Preferred
   * when set; the original is only a fallback.
   */
  previewPath?: string | null;
  /** Subdir under the app data dir where a natively captured photo is stored. */
  subdir?: string;
}>();

const emit = defineEmits<{
  'update:file': [data: File | undefined];
  'update:path': [path: string | undefined];
  'update:processing': [processing: boolean];
}>();

/** Referenzen auf die versteckten q-file-Inputs (Kamera / Galerie). */
const cameraInputRef = ref<QFile>();
const galleryInputRef = ref<QFile>();

/** Das vom Benutzer gewählte File-Objekt (v-model beider q-files). */
const imageFile = ref<File>();

/** Pfad eines per nativer Kamera aufgenommenen Fotos (bereits auf der Platte). */
const capturedPath = ref<string | null>(null);

/** True while a captured/picked photo is being stored and downscaled. */
const processing = ref(false);
const setProcessing = (value: boolean) => {
  processing.value = value;
  emit('update:processing', value);
};

/** Temporäre Object-URL für die lokale Vorschau. */
const localPreviewUrl = ref<string | null>(null);

const placeholderImage = '/upload_fabric.png';

/** Sources that failed to load, so the next candidate is shown instead. */
const failedImages = ref<string[]>([]);

/**
 * Display source: local/captured first, then the downscaled preview (as every
 * list/card in the app does), then the full-resolution original, then placeholder.
 * A missing/undecodable file therefore never blanks the dialog while the other
 * path still loads.
 */
const computedImage = computed<string>(() => {
  const candidates: string[] = [];
  if (localPreviewUrl.value) candidates.push(localPreviewUrl.value);
  if (capturedPath.value) candidates.push(convertFileSrc(capturedPath.value));
  if (props.previewPath) candidates.push(convertFileSrc(props.previewPath));
  if (modelValue.value) candidates.push(convertFileSrc(modelValue.value));
  return candidates.find((src) => !failedImages.value.includes(src)) ?? placeholderImage;
});

/** On a load failure, drop the source so the other path (or the placeholder) is used. */
const onImageError = () => {
  const failed = computedImage.value;
  if (failed !== placeholderImage && !failedImages.value.includes(failed)) {
    failedImages.value = [...failedImages.value, failed];
  }
};

watch(imageFile, (newFile) => {
  if (localPreviewUrl.value) {
    URL.revokeObjectURL(localPreviewUrl.value);
    localPreviewUrl.value = null;
  }
  if (newFile) {
    localPreviewUrl.value = URL.createObjectURL(newFile);
  }
  emit('update:file', newFile ?? undefined);
});

onBeforeUnmount(() => {
  if (localPreviewUrl.value) {
    URL.revokeObjectURL(localPreviewUrl.value);
    localPreviewUrl.value = null;
  }
});

/** Öffnet die Kamera (WebView-Input, Fallback). */
const triggerCamera = () => {
  if (props.readonly) return;
  cameraInputRef.value?.pickFiles();
};

/**
 * Nimmt ein Foto mit der nativen System-Kamera auf. Das Bild wird **sofort**
 * angezeigt; die Verkleinerung/Preview läuft danach im Hintergrund. Ist die native
 * Kamera nicht verfügbar (z. B. Desktop), wird der Kamera-Input als Fallback genutzt.
 */
const triggerTakePhoto = async () => {
  if (props.readonly) return;
  if (!useNativePicker) {
    // Must open the input synchronously: an await would drop the user activation.
    cameraInputRef.value?.pickFiles();
    return;
  }
  const path = await takePhotoToDisk(props.subdir ?? 'fabric', (temp) => {
    capturedPath.value = temp;
    emit('update:path', temp);
    setProcessing(true);
  });
  setProcessing(false);
  if (path) {
    capturedPath.value = path;
    emit('update:path', path);
    return;
  }
  if (capturedPath.value) {
    // Ablage fehlgeschlagen: die optimistische Vorschau zurücknehmen.
    capturedPath.value = null;
    emit('update:path', undefined);
  }
  cameraInputRef.value?.pickFiles();
};

/** Öffnet die Galerie/Dateiauswahl (zuerst der native Picker, sonst Web-Input). */
const triggerGallery = async () => {
  if (props.readonly) return;
  if (!useNativePicker) {
    // Must open the input synchronously: an await would drop the user activation.
    galleryInputRef.value?.pickFiles();
    return;
  }
  const path = await pickImageToDisk(props.subdir ?? 'fabric', (temp) => {
    capturedPath.value = temp;
    emit('update:path', temp);
    setProcessing(true);
  });
  setProcessing(false);
  if (path) {
    capturedPath.value = path;
    emit('update:path', path);
    return;
  }
  if (capturedPath.value) {
    capturedPath.value = null;
    emit('update:path', undefined);
  }
  galleryInputRef.value?.pickFiles();
};

const deleteImage = () => {
  if (capturedPath.value) {
    capturedPath.value = null;
    emit('update:path', undefined);
    return;
  }
  if (localPreviewUrl.value) {
    URL.revokeObjectURL(localPreviewUrl.value);
    localPreviewUrl.value = null;
    imageFile.value = undefined;
    emit('update:file', undefined);
    return;
  }
  if (modelValue.value) {
    modelValue.value = null;
    emit('update:file', undefined);
  }
};

/** Öffnet das Originalfoto (volle Qualität) über das System zum Teilen/Ansehen. */
const shareOriginal = async () => {
  if (!modelValue.value) return;
  await shareFile(modelValue.value);
};

const openOriginal = async () => {
  if (!isDesktop || !modelValue.value) return;
  try {
    await openPath(modelValue.value);
  } catch {
    Notify.create({ type: 'negative', message: t('fileActions.openFailed') });
  }
};

const saveCopy = async () => {
  const source = modelValue.value;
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
</script>

<style lang="scss" scoped>
.photo-frame {
  width: fit-content;
  margin: 0 auto;
}

.desktop-media-actions {
  flex-wrap: wrap;
}
</style>
