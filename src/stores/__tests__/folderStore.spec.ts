import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { useFolderStore } from 'src/stores/folderStore';

vi.mock('src/api/folder', () => ({
  folderApi: {
    getFolders: vi.fn(),
    saveFolder: vi.fn(),
    deleteFolder: vi.fn(),
    moveEntry: vi.fn(),
  },
}));
import { folderApi } from 'src/api/folder';

describe('folderStore', () => {
  beforeEach(() => setActivePinia(createPinia()));

  it('loads each scope lazily and creates a folder in that scope', async () => {
    const folder = { id: 'f1', scope: 'fabric', name: 'Leinen', parentId: null };
    vi.mocked(folderApi.getFolders).mockResolvedValue([]);
    vi.mocked(folderApi.saveFolder).mockResolvedValue(folder);
    const store = useFolderStore();

    await store.loadFolders('fabric');
    await store.loadFolders('fabric');
    expect(folderApi.getFolders).toHaveBeenCalledTimes(1);
    await store.createFolder('fabric', 'Leinen');
    expect(store.folders.fabric).toEqual([folder]);
  });
});
