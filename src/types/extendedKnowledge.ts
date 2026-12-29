export interface KnowledgeFile {
  id: string;
  path: string;
  previewPath: string | null;
  displayName: string | null;
}

export interface NewKnowledgeFile {
  path: string;
  previewPath?: string | null;
  displayName?: string | null;
}

export interface Knowledge {
  id: string;
  name: string;
  notes: string | null;
  folderId: string | null;
  files: KnowledgeFile[];
}

export interface KnowledgeWrite extends Knowledge {
  baseMetadata?: Pick<Knowledge, 'name' | 'notes'>;
  newFiles?: NewKnowledgeFile[];
  deletedFileIds?: string[];
  renamedFiles?: { id: string; displayName: string }[];
}
