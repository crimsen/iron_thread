import type { Project } from 'src/types/extendenProject';
import type { FieldConfigProject } from '../generic/genericType';
import type { Ref } from 'vue';
import { useProjectStore } from 'src/stores/projectStore';

export const schema: FieldConfigProject[] = [
  { key: 'fotoPaths', label: 'fields.fotoPaths', type: 'MultipleFotos', wide: true },
  { key: 'name', label: 'fields.name', type: 'text' },
  { key: 'size', label: 'fields.size', type: 'number' },
  { key: 'personId', label: 'fields.person', type: 'PersonSelect' },
  { key: 'fabrics', label: 'fields.fabrics', type: 'ModifyFabrics', wide: true },
  { key: 'fabricCosts', label: 'fields.fabricCosts', type: 'FabricCosts', wide: true },
  { key: 'patterns', label: 'fields.patterns', type: 'ProjectPatterns', wide: true },
  { key: 'notes', label: 'fields.notes', type: 'notes', wide: true },
];

export const emptyProject: Project = {
  id: '',
  name: '',
  size: null,
  personId: null,
  folderId: null,
  fabrics: [],
  patterns: [],
  fotoPaths: [],
  fotoPreviewPaths: [],
  newFotoPaths: [],
  totalCosts: null,
  fabricCosts: [],
  notes: null,
};

export const emitCancel = (
  modifyProject: Ref<Project | undefined> | undefined = undefined,
  showDialog: Ref<boolean> | undefined = undefined,
) => {
  if (modifyProject) modifyProject.value = undefined;
  if (showDialog) showDialog.value = false;
};

export const emitSave = async (
  value: Project,
  photo: File | undefined = undefined,
  showDialog: Ref<boolean> | undefined = undefined,
) => {
  const projectStore = useProjectStore();
  await projectStore.saveProject(value);
  if (showDialog) showDialog.value = false;
};

export const emitDelete = async (
  project: Project,
  showDialog: Ref<boolean> | undefined = undefined,
) => {
  const projectStore = useProjectStore();
  await projectStore.deleteProject(project);
  if (showDialog) showDialog.value = false;
};
