<template>
  <!--
    LoadingSpinner.vue
    Kleinere, kompakte Lade-Animation für den Einsatz in Buttons,
    Input-Feldern oder als Platzhalter in Listenelementen.
    Nutzt das Glass-Design-System der Anwendung.
  -->
  <div
    class="loading-spinner"
    :class="[`spinner--${size}`, colorClass]"
    role="status"
    aria-label="Lädt"
  >
    <div class="spinner-ring" />
    <span class="spinner-sr-only" v-if="label">{{ label }}</span>
  </div>
</template>

<script setup lang="ts">
/**
 * @file LoadingSpinner.vue
 *
 * Kleiner, leichter Lade-Indikator für wiederholte Nutzung z. B. in Buttons,
 * Formular-Feldern oder als Platzhalter während asynchroner Operationen.
 *
 * @example
 * ```vue
 * <LoadingSpinner size="sm" color="primary" />
 * <LoadingSpinner size="md" label="Bitte warten…" />
 * ```
 */

import { computed } from 'vue';

// ─── Props ──────────────────────────────────────────────────
const props = withDefaults(
  defineProps<{
    /** Größe des Spinners: 'sm' (16px), 'md' (24px) oder 'lg' (36px) */
    size?: 'sm' | 'md' | 'lg';
    /** Farbe als CSS-Farbwert oder einer der Quasar-Farbnamen (primary, secondary, …) */
    color?: string;
    /** Optionaler Text, der nur für Screenreader ausgegeben wird */
    label?: string;
  }>(),
  {
    size: 'md',
    color: 'primary',
    label: '',
  },
);

// ─── CSS-Klasse für die Farbe ───────────────────────────────
const colorClass = computed((): string => {
  // Quasar-Built-in-Farben (class="text-primary") oder benutzerdefinierte Farbe
  const quasarColors = [
    'primary',
    'secondary',
    'accent',
    'positive',
    'negative',
    'info',
    'warning',
    'dark',
    'white',
    'black',
  ];
  return quasarColors.includes(props.color) ? `text-${props.color}` : '';
});
</script>

<style scoped>
/* ─── Basis: Container ──────────────────────────────────── */
.loading-spinner {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  vertical-align: middle;
}

/* ─── Der rotierende Ring ───────────────────────────────── */
.spinner-ring {
  display: block;
  border-style: solid;
  border-color: currentColor;
  border-top-color: transparent;
  border-radius: 50%;
  animation: spin 0.65s linear infinite;
  box-sizing: border-box;
}

/* ─── Größen ────────────────────────────────────────────── */
.spinner--sm .spinner-ring {
  width: 16px;
  height: 16px;
  border-width: 2px;
}

.spinner--md .spinner-ring {
  width: 24px;
  height: 24px;
  border-width: 3px;
}

.spinner--lg .spinner-ring {
  width: 36px;
  height: 36px;
  border-width: 4px;
}

/* ─── Screenreader-only-Label ────────────────────────────── */
.spinner-sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  margin: -1px;
  padding: 0;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  border: 0;
  white-space: nowrap;
}

/* ─── Keyframe-Animation ────────────────────────────────── */
@keyframes spin {
  from {
    transform: rotate(0deg);
  }
  to {
    transform: rotate(360deg);
  }
}
</style>
