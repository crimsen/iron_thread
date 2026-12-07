/**
 * KindOfFabric models - Schema, default values and helper functions
 * for KindOfFabric CRUD dialogs.
 *
 * @module KindOfFabricModels
 */

import type { KindOfFabric } from 'src/types/kindOfFabric';
import type { FieldConfigKindOfFabric } from '../generic/genericType';
import type { Ref } from 'vue';
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';

/**
 * Form schema for KindOfFabric dialog.
 * Contains only a `name` text field since KindOfFabric has only `id` and `name`.
 */
export const schema: FieldConfigKindOfFabric[] = [
  { key: 'name', label: 'fields.name', type: 'text' },
];

/**
 * Empty / default KindOfFabric object used when creating a new entry.
 * The ID is set to -1, signaling to the API that this is a new record.
 */
export const emptyKindOfFabric: KindOfFabric = {
  id: -1,
  name: '',
  presetKey: null,
};

/**
 * Display name of a kind-of-fabric: preset entries are translated via i18n,
 * user-created entries show their stored name.
 */
export const kindOfFabricName = (kind: KindOfFabric, t: (key: string) => string): string =>
  kind.presetKey ? t(`kindOfFabrics.presets.${kind.presetKey}`) : kind.name;

/**
 * Close a dialog without saving.
 *
 * @param showDialog - Optional ref to the dialog's v-model (sets to false)
 */
export const emitCancel = (showDialog: Ref<boolean> | undefined = undefined) => {
  if (showDialog) showDialog.value = false;
};

/**
 * Save a KindOfFabric entry via the store and close the dialog.
 *
 * @param kindOfFabric - The KindOfFabric data to persist
 * @param showDialog - Optional ref to the dialog's v-model (sets to false on success)
 */
export const emitSave = async (
  kindOfFabric: KindOfFabric,
  showDialog: Ref<boolean> | undefined = undefined,
) => {
  const kindOfFabricStore = useKindOfFabricStore();
  await kindOfFabricStore.saveKindOfFabric(kindOfFabric);
  if (showDialog) showDialog.value = false;
};

/**
 * Delete a KindOfFabric entry via the store and close the dialog.
 *
 * @param kindOfFabric - The KindOfFabric entry to delete
 * @param showDialog - Optional ref to the dialog's v-model (sets to false on success)
 */
export const emitDelete = async (
  kindOfFabric: KindOfFabric,
  showDialog: Ref<boolean> | undefined = undefined,
) => {
  const kindOfFabricStore = useKindOfFabricStore();
  await kindOfFabricStore.deleteKindOfFabric(kindOfFabric);
  if (showDialog) showDialog.value = false;
};
