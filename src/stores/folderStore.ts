import { defineStore, acceptHMRUpdate } from 'pinia';
import { folderApi, type FolderScope } from 'src/api/folder';
import type { Folder } from 'src/types/folder';

export const useFolderStore = defineStore('folderStore', {
  state: () => ({
    folders: {} as Partial<Record<FolderScope, Folder[]>>,
    folderSnapshots: {} as Partial<Record<FolderScope, Folder[]>>,
    loadRequests: {} as Partial<Record<FolderScope, number>>,
  }),
  actions: {
    async loadFolders(scope: FolderScope, force = false) {
      if (this.folderSnapshots[scope] && !force) return this.folders[scope]!;
      const request = (this.loadRequests[scope] ?? 0) + 1;
      this.loadRequests[scope] = request;
      const folders = await folderApi.getFolders(scope);
      if (this.loadRequests[scope] === request) {
        this.folders[scope] = folders;
        this.folderSnapshots[scope] = folders;
      }
      return this.folders[scope] ?? folders;
    },
    async createFolder(scope: FolderScope, name: string, parentId?: string | null) {
      const folder = await folderApi.saveFolder(scope, name, undefined, parentId);
      (this.folders[scope] ??= []).push(folder);
      return folder;
    },
    async renameFolder(scope: FolderScope, id: string, name: string, parentId: string | null) {
      const folder = await folderApi.saveFolder(scope, name, id, parentId);
      const index = this.folders[scope]?.findIndex((item) => item.id === id) ?? -1;
      if (index >= 0) this.folders[scope]![index] = folder;
      return folder;
    },
    async deleteFolder(scope: FolderScope, id: string) {
      await folderApi.deleteFolder(id);
      try {
        await this.loadFolders(scope, true);
        return true;
      } catch {
        return false;
      }
    },
    moveEntry(scope: FolderScope, id: string, folderId?: string | null) {
      return folderApi.moveEntry(scope, id, folderId);
    },
  },
});

if (import.meta.hot) import.meta.hot.accept(acceptHMRUpdate(useFolderStore, import.meta.hot));
