// Model definitions for Pattern components.
// Defines the form schema and helper functions for pattern CRUD operations.

import type { Pattern } from 'src/types/extendedPattern';
import type { FieldConfigPattern } from '../generic/genericType';
import type { Ref } from 'vue';
import { usePatternStore } from 'src/stores/patternStore';

/**
 * Form field schema for pattern input dialogs.
 * Each entry defines a form field with its key, label, and input type.
 */
export const schema: FieldConfigPattern[] = [
  { key: 'filePaths', label: 'fields.filePaths', type: 'filePath', wide: true },
  { key: 'name', label: 'fields.name', type: 'text' },
  { key: 'designer', label: 'fields.designer', type: 'text', suggestions: 'designers' },
  { key: 'sizes', label: 'fields.sizes', type: 'sizes', wide: true },
  { key: 'categories', label: 'fields.categories', type: 'categories', wide: true },
  { key: 'price', label: 'fields.price', type: 'number' },
  { key: 'notes', label: 'fields.notes', type: 'notes', wide: true },
  { key: 'projects', label: 'fields.projects', type: 'ModifyProjects', wide: true },
];

/** An empty Pattern object used as a template for creating new patterns. */
export const emptyPattern: Pattern = {
  id: '',
  name: null,
  designer: null,
  sizes: [],
  categories: [],
  price: null,
  notes: null,
  folderId: null,
  projects: [],
  filePaths: [],
  newFilePaths: [],
  mainFilePath: null,
  displayNames: {},
};

/**
 * Emit a cancel event: reset the working copy and close the dialog.
 * @param modifyPattern - Optional ref to the pattern being edited
 * @param showDialog - Optional ref to the dialog visibility state
 */
export const emitCancel = (
  modifyPattern: Ref<Pattern | undefined> | undefined = undefined,
  showDialog: Ref<boolean> | undefined = undefined,
) => {
  if (modifyPattern) modifyPattern.value = undefined;
  if (showDialog) showDialog.value = false;
};

/**
 * Emit a save event: persist the pattern via the store and close the dialog.
 *
 * The store's `isSaving` flag is automatically set to `true` during the operation,
 * which triggers the `LoadingOverlay` in both `GenericInputs` and `PatternCard`.
 *
 * @param value - The pattern data to save
 * @param showDialog - Optional ref to the dialog visibility state (closed on success)
 */
export const emitSave = async (
  value: Pattern,
  showDialog: Ref<boolean> | undefined = undefined,
) => {
  const patternStore = usePatternStore();
  await patternStore.savePattern(value);
  if (showDialog) showDialog.value = false;
};

/**
 * Emit a delete event: remove the pattern via the store and close the dialog.
 *
 * Note: The `deletePattern` action currently does not set `isSaving` because it
 * is a fire-and-forget operation without a separate loading indicator. If a loading
 * overlay is desired during deletion as well, add `this.isSaving = true/false` to
 * the store's `deletePattern` action.
 *
 * @param pattern - The pattern to delete
 * @param showDialog - Optional ref to the dialog visibility state (closed on success)
 */
export const emitDelete = async (
  pattern: Pattern,
  showDialog: Ref<boolean> | undefined = undefined,
) => {
  const patternStore = usePatternStore();
  await patternStore.deletePattern(pattern);
  if (showDialog) showDialog.value = false;
};
