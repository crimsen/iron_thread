import { invoke } from '@tauri-apps/api/core';
import type { Folder } from 'src/types/folder';

export type FolderScope = 'fabric' | 'pattern' | 'project' | 'person' | 'knowledge';

export const folderApi = {
  getFolders: (scope: FolderScope) => invoke<Folder[]>('get_folders', { scope }),
  saveFolder: (scope: FolderScope, name: string, id?: string, parentId?: string | null) =>
    invoke<Folder>('save_folder', { id: id ?? null, scope, name, parentId: parentId ?? null }),
  deleteFolder: (folderId: string) => invoke<void>('delete_folder', { folderId }),
  moveEntry: (scope: FolderScope, id: string, folderId?: string | null) =>
    invoke<void>('move_entry', { scope, id, folderId: folderId ?? null }),
};
