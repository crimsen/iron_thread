import type { Fabric } from 'src/types/extendedFabric';
import type { FieldConfigFabric } from '../generic/genericType';
import type { Ref } from 'vue';
import { useFabricStore } from 'src/stores/fabricStore';

export const schema: FieldConfigFabric[] = [
  { key: 'fotoPath', label: 'fields.fotoPath', type: 'fotoPath', wide: true },
  { key: 'name', label: 'fields.name', type: 'text' },
  { key: 'kindOfFabricId', label: 'fields.kindOfFabric', type: 'KindOfFabricSelect' },
  { key: 'length', label: 'fields.length', type: 'number' },
  { key: 'width', label: 'fields.width', type: 'number' },
  { key: 'totalCosts', label: 'fields.totalPaid', type: 'number' },
  { key: 'costs', label: 'fields.costs', type: 'number' },
  { key: 'producer', label: 'fields.producer', type: 'text', suggestions: 'producers' },
  { key: 'dateOfPurchase', label: 'fields.dateOfPurchase', type: 'date' },
];

export const emptyFabric: Fabric = {
  id: '',
  name: null,
  length: null,
  width: null,
  costs: null,
  totalCosts: null,
  fotoPath: null,
  fotoPreviewPath: null,
  newFotoPath: null,
  producer: null,
  kindOfFabricId: null,
  dateOfPurchase: null,
  hidden: false,
  folderId: null,
  projects: [],
};

export const emitCancel = (
  modifyFabric: Ref<Fabric | undefined> | undefined = undefined,
  showDialog: Ref<boolean> | undefined = undefined,
) => {
  if (modifyFabric) modifyFabric.value = undefined;
  if (showDialog) showDialog.value = false;
};

export const emitSave = async (value: Fabric, showDialog: Ref<boolean> | undefined = undefined) => {
  const fabricStore = useFabricStore();
  await fabricStore.saveFabric(value);
  if (showDialog) showDialog.value = false;
};

export const emitDelete = async (
  fabric: Fabric,
  showDialog: Ref<boolean> | undefined = undefined,
): Promise<boolean> => {
  const fabricStore = useFabricStore();
  const hidden = await fabricStore.deleteFabric(fabric);
  if (showDialog) showDialog.value = false;
  return hidden;
};
