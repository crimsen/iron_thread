import DOMPurify from 'dompurify';
import type {
  Knowledge,
  KnowledgeFile,
  KnowledgeWrite,
  NewKnowledgeFile,
} from 'src/types/extendedKnowledge';
import { generatePdfThumbnail, saveFileToDisk, type StagedPdf } from 'src/utils';

export function knowledgeNotesText(notes: string | null): string {
  if (!notes) return '';
  const withSpaces = notes.replace(/<\/(?:p|div|li|h[1-3])>|<br\s*\/?>/gi, ' ');
  return (
    DOMPurify.sanitize(`<div>${withSpaces}</div>`, {
      ALLOWED_TAGS: [],
      RETURN_DOM: true,
    })?.textContent?.trim() ?? ''
  );
}

export function knowledgeFileName(file: NewKnowledgeFile): string {
  return file.displayName?.trim() || (file.path.split(/[\\/]/).pop() ?? file.path);
}

export const isKnowledgePdf = (path: string) => /\.pdf$/i.test(path);

export async function stageKnowledgeFile(file: File): Promise<NewKnowledgeFile> {
  const ext = /\.(pdf|jpe?g|png)$/i.exec(file.name)?.[1];
  if (!ext) throw new Error('Unsupported knowledge attachment');
  const path = await saveFileToDisk(file, 'knowledge', ext.toLowerCase());
  return {
    path,
    displayName: file.name,
    previewPath: isKnowledgePdf(path) ? await generatePdfThumbnail(path) : null,
  };
}

export async function stageKnowledgePdf(file: StagedPdf): Promise<NewKnowledgeFile> {
  return {
    path: file.path,
    displayName: file.name ?? null,
    previewPath: await generatePdfThumbnail(file.path),
  };
}

export function emptyKnowledge(folderId: string | null): Knowledge {
  return { id: '', name: '', notes: null, folderId, files: [] };
}

export function matchesKnowledge(entry: Knowledge, search: string, folderId?: string | null) {
  const query = search.trim().toLocaleLowerCase();
  // `undefined` = no folder filtering (folders disabled); `null` = root, i.e. unfiled entries only.
  if (!query) return folderId === undefined || (entry.folderId ?? null) === folderId;
  return [entry.name, knowledgeNotesText(entry.notes), ...entry.files.map(knowledgeFileName)].some(
    (value) => value.toLocaleLowerCase().includes(query),
  );
}

export function knowledgeWrite(
  original: Knowledge,
  name: string,
  notes: string | null,
  existing: KnowledgeFile[],
  additions: NewKnowledgeFile[],
): KnowledgeWrite {
  const keptById = new Map(existing.map((file) => [file.id, file]));
  const deletedFileIds: string[] = [];
  const renamedFiles: NonNullable<KnowledgeWrite['renamedFiles']> = [];
  for (const previous of original.files) {
    const current = keptById.get(previous.id);
    if (!current) deletedFileIds.push(previous.id);
    else {
      const displayName = current.displayName?.trim();
      if (displayName && displayName !== knowledgeFileName(previous)) {
        renamedFiles.push({ id: current.id, displayName });
      }
    }
  }
  return {
    id: original.id,
    ...(original.id ? { baseMetadata: { name: original.name, notes: original.notes } } : {}),
    name: name === original.name ? name : name.trim(),
    notes: notes === original.notes || knowledgeNotesText(notes) ? notes : null,
    folderId: original.folderId,
    files: [],
    deletedFileIds,
    renamedFiles,
    newFiles: additions.map((file) => ({ ...file, displayName: knowledgeFileName(file) })),
  };
}
