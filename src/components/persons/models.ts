import type { Person } from 'src/types/extendedPerson';
import type { FieldConfigPerson } from '../generic/genericType';
import type { Ref } from 'vue';
import { usePersonStore } from 'src/stores/personStore';
export const schema: FieldConfigPerson[] = [
  { key: 'fotoPath', label: 'fields.fotoPath', type: 'fotoPath', wide: true, subdir: 'person' },
  { key: 'name', label: 'fields.name', type: 'text' },
  { key: 'measurements', label: 'fields.measurements', type: 'measurements', wide: true },
  { key: 'notes', label: 'fields.notes', type: 'notes', wide: true },
];
export const emptyPerson: Person = {
  id: '',
  name: null,
  notes: null,
  folderId: null,
  measurements: {},
  fotoPath: null,
  fotoPreviewPath: null,
  newFotoPath: null,
};
export const emitCancel = (
  person: Ref<Person | undefined> | undefined = undefined,
  dialog: Ref<boolean> | undefined = undefined,
) => {
  if (person) person.value = undefined;
  if (dialog) dialog.value = false;
};
export const emitSave = async (person: Person, dialog: Ref<boolean> | undefined = undefined) => {
  await usePersonStore().savePerson(person);
  if (dialog) dialog.value = false;
};
export const emitDelete = async (person: Person, dialog: Ref<boolean> | undefined = undefined) => {
  await usePersonStore().deletePerson(person);
  if (dialog) dialog.value = false;
};
