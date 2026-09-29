<template>
  <div class="relative-position self-center" style="width: fit-content">
    <!--
      Zeigt das Bild an: Entweder die lokale Vorschau (bei neu ausgewählter Datei)
      oder das bereits gespeicherte Bild aus dem Store (convertFileSrc),
      oder ein Platzhalter-Bild.
    -->
    <q-img
      :class="`border-radius-all ${thumbnail ? 'thumpnail' : 'thumpnail-input'} self-center`"
      :src="computedImage"
      @click="triggerUpload"
    />
    <!--
      Lösch-Button: Nur sichtbar, wenn ein Bild vorhanden ist und die Komponente
      nicht schreibgeschützt ist.
    -->
    <q-btn
      v-if="(computedImage !== placeholderImage) && !readonly"
      class="glass-btn glass-bg-negative q-ma-sm absolute-top-right"
      icon="delete"
      round
      size="sm"
      style="z-index: 999; pointer-events: auto"
      @click.stop="deleteImage"
    />
    <slot></slot>
    <!--
      Unsichtbarer Datei-Input (q-file). Sobald der Benutzer eine Datei auswählt,
      wird imageFile über v-model aktualisiert und der watch-Handler erzeugt
      sofort eine lokale Vorschau per URL.createObjectURL.
    -->
    <q-file
      v-if="!readonly"
      ref="fileInputRef"
      accept="image/*"
      v-model="imageFile"
      v-show="false"
      capture="environment"
    />
  </div>
</template>

<script setup lang="ts">
/**
 * @file GenericPhoto.vue
 *
 * Universelle Komponente zum Anzeigen und Hochladen eines einzelnen Fotos.
 * Unterstützt:
 * - Anzeige eines bereits gespeicherten Bildes (über modelValue = Dateipfad)
 * - Lokale Vorschau per Object URL sofort nach der Dateiauswahl
 * - Löschen des aktuellen Bildes
 *
 * @emits update:file – Wird gefeuert, wenn eine neue Datei ausgewählt oder
 *   gelöscht wird. Der Parent (GenericInputs) übergibt das File-Objekt
 *   dann beim Speichern an das Backend.
 */

import { computed, ref, watch, onBeforeUnmount } from 'vue';
import { convertFileSrc } from '@tauri-apps/api/core';
import type { QFile } from 'quasar';

// ── Props / V-Model ────────────────────────────────────────────

/**
 * modelValue: Der Dateipfad des gespeicherten Bildes (aus der DB).
 * - Beim Erstellen: `null` → Platzhalter wird angezeigt
 * - Beim Bearbeiten: Pfad-String → Bild wird via convertFileSrc geladen
 */
const modelValue = defineModel<string | null>();

const props = defineProps<{
  readonly?: boolean;
  thumbnail?: boolean;
}>();

const emit = defineEmits<{
  /**
   * Wird ausgelöst, wenn der Benutzer eine Datei auswählt (`file` is defined)
   * oder das Bild löscht (`file` is undefined).
   */
  'update:file': [data: File | undefined];
}>();

// ── Reaktive Zustände ──────────────────────────────────────────

/** Referenz auf den versteckten q-file-Input */
const fileInputRef = ref<QFile>();

/** Das vom Benutzer ausgewählte File-Objekt (wird via v-model auf q-file gesetzt) */
const imageFile = ref<File>();

/**
 * Temporäre Object-URL für die lokale Vorschau.
 * Wird via `URL.createObjectURL(file)` erzeugt, sobald der Benutzer
 * eine Datei auswählt – noch bevor gespeichert wird.
 */
const localPreviewUrl = ref<string | null>(null);

/** Platzhalter-Bild, wenn kein Foto vorhanden ist */
const placeholderImage = '/upload_fabric.png';

// ── Computed ───────────────────────────────────────────────────

/**
 * Ermittelt die anzuzeigende Bild-URL:
 * 1. Lokale Vorschau (nach Dateiauswahl, vor dem Speichern)
 * 2. Gespeichertes Bild aus der DB (via Tauri's convertFileSrc)
 * 3. Platzhalter
 */
const computedImage = computed<string>(() => {
  if (localPreviewUrl.value) {
    return localPreviewUrl.value;
  }
  if (modelValue.value) {
    return convertFileSrc(modelValue.value);
  }
  return placeholderImage;
});

// ── Watcher: Lokale Vorschau bei Dateiauswahl ──────────────────

/**
 * Sobald der Benutzer eine Datei über den q-file-Dialog auswählt,
 * wird `imageFile` aktualisiert. Dieser Watcher erzeugt sofort eine
 * lokale Vorschau per Object URL und benachrichtigt den Parent.
 *
 * Alte Object URLs werden revokt, um Speicherlecks zu vermeiden.
 */
watch(imageFile, (newFile) => {
  // Vorherige Object-URL aufräumen
  if (localPreviewUrl.value) {
    URL.revokeObjectURL(localPreviewUrl.value);
    localPreviewUrl.value = null;
  }

  if (newFile) {
    // Lokale Vorschau erzeugen
    localPreviewUrl.value = URL.createObjectURL(newFile);
  }

  // Parent über die Dateiauswahl informieren
  emit('update:file', newFile ?? undefined);
});

// ── Lifecycle ──────────────────────────────────────────────────

/**
 * Beim Zerstören der Komponente die lokale Object-URL aufräumen,
 * falls sie noch nicht revokt wurde.
 */
onBeforeUnmount(() => {
  if (localPreviewUrl.value) {
    URL.revokeObjectURL(localPreviewUrl.value);
    localPreviewUrl.value = null;
  }
});

// ── Aktionen ───────────────────────────────────────────────────

/**
 * Öffnet den Datei-Dialog.
 * Nur im Nicht-Readonly-Modus verfügbar.
 */
const triggerUpload = () => {
  if (props.readonly) return;
  fileInputRef.value?.pickFiles();
};

/**
 * Löscht das aktuelle Bild:
 * - Bei lokaler Vorschau (Object URL): URL revoken und zurücksetzen
 * - Bei gespeichertem Bild (modelValue): modelValue zurücksetzen
 *
 * Danach wird der Parent via `update:file` informiert.
 */
const deleteImage = () => {
  if (localPreviewUrl.value) {
    // Lokale Vorschau löschen
    URL.revokeObjectURL(localPreviewUrl.value);
    localPreviewUrl.value = null;
    imageFile.value = undefined;
    emit('update:file', undefined);
    return;
  }
  if (modelValue.value) {
    // Gespeichertes Bild löschen
    modelValue.value = null;
    emit('update:file', undefined);
  }
};
</script>

<style lang="scss" scoped>
/* Keine zusätzlichen Styles nötig – Klassen werden von Quasar bereitgestellt. */
</style>
