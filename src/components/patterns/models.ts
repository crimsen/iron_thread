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
  { key: 'filePaths', label: 'PDF', type: 'filePath' },
  { key: 'name', label: 'Name', type: 'text' },
  { key: 'designer', label: 'Designer', type: 'text' },
  { key: 'price', label: 'Price', type: 'number' },
  { key: 'projects', label: 'Projects', type: 'ModifyProjects' },
];

/** An empty Pattern object used as a template for creating new patterns. */
export const emptyPattern: Pattern = {
  id: -1,
  name: null,
  designer: null,
  price: null,
  projects: [],
  filePath: null,
  filePaths: [],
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
 * @param value - The pattern data to save
 * @param showDialog - Optional ref to the dialog visibility state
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
 * @param pattern - The pattern to delete
 * @param showDialog - Optional ref to the dialog visibility state
 */
export const emitDelete = async (
  pattern: Pattern,
  showDialog: Ref<boolean> | undefined = undefined,
) => {
  const patternStore = usePatternStore();
  await patternStore.deletePattern(pattern);
  if (showDialog) showDialog.value = false;
};
