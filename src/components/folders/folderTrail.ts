import type { Folder } from 'src/types/folder';

export function folderTrail(folders: Folder[], id: string | null): Folder[] {
  const chain: Folder[] = [];
  while (id) {
    const folder = folders.find((item) => item.id === id);
    if (!folder || chain.includes(folder)) break;
    chain.unshift(folder);
    id = folder.parentId;
  }
  return chain;
}
