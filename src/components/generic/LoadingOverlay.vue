<template>
  <Teleport to="body">
    <Transition name="overlay-fade">
      <div
        v-if="loading"
        class="loading-overlay"
        :class="positionClass"
        role="alertdialog"
        aria-busy="true"
        aria-live="polite"
      >
        <div class="overlay-backdrop" :class="positionClass" />
        <div class="overlay-content">
          <div class="overlay-spinner">
            <div class="overlay-spinner-ring" />
          </div>
          <p v-if="label" class="overlay-label">{{ label }}</p>
          <q-linear-progress
            v-if="showProgress"
            :value="progressNormalized"
            class="overlay-progress"
            color="primary"
            track-color="rgba(255,255,255,0.2)"
            size="12px"
            rounded
            animation-speed="600"
          />
          <span v-if="showProgress && showPercent" class="overlay-percent">
            {{ Math.round(progress) }}%
          </span>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<script setup lang="ts">
/**
 * @file LoadingOverlay.vue
 *
 * Wiederverwendbare Überlagerungs-Komponente für Ladezustände.
 * Bietet eine Glass-Matte mit:
 *  - zentriertem Spinner
 *  - optionalem Label-Text
 *  - optionalem Fortschrittsbalken (0-100)
 *  - Wahl zwischen fixed (ganzer Bildschirm) und absolute (Elternelement)
 *
 * Die Sichtbarkeit wird über `loading` gesteuert; die Komponente
 * nutzt `<Transition>` mit einem sanften Fade- + Scale-Effekt.
 */

import { computed } from 'vue';

const props = withDefaults(
  defineProps<{
    loading: boolean;
    label?: string;
    progress?: number;
    absolute?: boolean;
    showPercent?: boolean;
  }>(),
  {
    loading: false,
    label: '',
    progress: -1,
    absolute: false,
    showPercent: false,
  },
);

const positionClass = computed((): string =>
  props.absolute ? 'overlay--absolute' : 'overlay--fixed',
);

const progressNormalized = computed((): number => {
  if (props.progress < 0) return 0;
  return Math.min(1, Math.max(0, props.progress / 100));
});

const showProgress = computed((): boolean => props.progress >= 0);
</script>

<style scoped>
.loading-overlay {
  z-index: 9999;
  display: flex;
  align-items: center;
  justify-content: center;
}
.loading-overlay.overlay--fixed {
  position: fixed;
  inset: 0;
}
.loading-overlay.overlay--absolute {
  position: absolute;
  inset: 0;
}

.overlay-backdrop {
  z-index: -1;
  background: rgba(226, 232, 240, 0.55);
  -webkit-backdrop-filter: blur(12px) saturate(140%);
  backdrop-filter: blur(12px) saturate(140%);
}
.overlay-backdrop.overlay--fixed {
  position: fixed;
  inset: 0;
}
.overlay-backdrop.overlay--absolute {
  position: absolute;
  inset: 0;
}

.overlay-content {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 16px;
  padding: 32px 40px;
  background: rgba(255, 255, 255, 0.55);
  -webkit-backdrop-filter: blur(28px) saturate(180%);
  backdrop-filter: blur(28px) saturate(180%);
  border: 1px solid rgba(255, 255, 255, 0.6);
  border-right-color: rgba(255, 255, 255, 0.2);
  border-bottom-color: rgba(255, 255, 255, 0.15);
  border-radius: var(--it-radius);
  box-shadow:
    0 12px 48px rgba(31, 38, 135, 0.18),
    inset 0 1px 0 rgba(255, 255, 255, 0.6);
}

.overlay-spinner {
  display: flex;
  align-items: center;
  justify-content: center;
}
.overlay-spinner-ring {
  display: block;
  width: 48px;
  height: 48px;
  border: 5px solid var(--q-primary, #6d4df2);
  border-top-color: transparent;
  border-radius: 50%;
  animation: overlay-spin 0.75s linear infinite;
  box-sizing: border-box;
}

.overlay-label {
  margin: 0;
  font-size: 1.05rem;
  font-weight: 600;
  color: rgba(40, 40, 40, 0.92);
  text-shadow: 0 1px 3px rgba(255, 255, 255, 0.5);
  text-align: center;
  user-select: none;
}

.overlay-progress {
  width: 240px;
  max-width: 100%;
  border-radius: 999px;
}
.overlay-percent {
  font-size: 0.85rem;
  font-weight: 600;
  color: rgba(40, 40, 40, 0.7);
  user-select: none;
}

.overlay-fade-enter-active,
.overlay-fade-leave-active {
  transition:
    opacity 0.35s cubic-bezier(0.25, 0.8, 0.25, 1),
    transform 0.35s cubic-bezier(0.25, 0.8, 0.25, 1);
}
.overlay-fade-enter-from,
.overlay-fade-leave-to {
  opacity: 0;
  transform: scale(0.92);
}
.overlay-fade-enter-to,
.overlay-fade-leave-from {
  opacity: 1;
  transform: scale(1);
}

@keyframes overlay-spin {
  from {
    transform: rotate(0deg);
  }
  to {
    transform: rotate(360deg);
  }
}
</style>
