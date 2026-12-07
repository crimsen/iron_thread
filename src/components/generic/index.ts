/**
 * @file components/generic/index.ts
 *
 * Barrel-Export für generische Komponenten.
 * Ermöglicht bequeme Imports über:
 * ```typescript
 * import { LoadingSpinner, LoadingOverlay } from 'components/generic';
 * ```
 *
 * @see LoadingSpinner   – Kompakter Lade-Indikator für Buttons/Inline
 * @see LoadingOverlay   – Vollbild-/Element-Overlay mit Spinner und Fortschritt
 */

export { default as LoadingSpinner } from './LoadingSpinner.vue';
export { default as LoadingOverlay } from './LoadingOverlay.vue';
