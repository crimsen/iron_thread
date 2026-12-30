import { beforeEach, describe, expect, it, vi } from 'vitest';
import { generatePdfThumbnail, saveFileToDisk } from 'src/utils';
import type { Knowledge, KnowledgeFile } from 'src/types/extendedKnowledge';
import { knowledgeWrite, matchesKnowledge, stageKnowledgeFile } from '../knowledgeDraft';

vi.mock('src/utils', () => ({ generatePdfThumbnail: vi.fn(), saveFileToDisk: vi.fn() }));
beforeEach(() => vi.resetAllMocks());

function attachment(id: string, displayName: string): KnowledgeFile {
  return { id, path: `/data/knowledge/${id}.pdf`, previewPath: null, displayName };
}
const original: Knowledge = {
  id: 'entry',
  name: 'Säume',
  notes: '<p>Blindstich &amp; Kräuseln</p>',
  folderId: 'other',
  files: [
    attachment('remove', 'Alt'),
    attachment('rename', 'Vorlage.pdf'),
    attachment('keep', 'Stilstich.pdf'),
  ],
};

describe('knowledge drafts', () => {
  it('lists only unfiled entries at the root and a folder’s own entries when one is selected', () => {
    // `undefined` = folders disabled (no filtering); `null` = root, i.e. unfiled only.
    expect(matchesKnowledge(original, '', undefined)).toBe(true);
    expect(matchesKnowledge(original, '', null)).toBe(false);
    expect(matchesKnowledge(original, '', 'other')).toBe(true);
    expect(matchesKnowledge(original, '', 'selected')).toBe(false);
  });

  it('searches names, plain notes and visible filenames across folders only when queried', () => {
    expect(matchesKnowledge(original, 'SÄUME', 'selected')).toBe(true);
    expect(matchesKnowledge(original, 'Blindstich & Kräuseln', 'selected')).toBe(true);
    expect(matchesKnowledge(original, 'vorlage.pdf', 'selected')).toBe(true);
    expect(matchesKnowledge(original, '<p>', 'selected')).toBe(false);
  });

  it('sends explicit removed and changed IDs, no keep-list, and retains notes-only or title-only entries', () => {
    const data = knowledgeWrite(
      original,
      ' Säume ',
      original.notes,
      [attachment('rename', 'Neu.pdf'), attachment('keep', 'Stilstich.pdf')],
      [],
    );
    expect(data).toMatchObject({
      name: 'Säume',
      baseMetadata: { name: original.name, notes: original.notes },
      notes: original.notes,
      files: [],
      deletedFileIds: ['remove'],
      renamedFiles: [{ id: 'rename', displayName: 'Neu.pdf' }],
      newFiles: [],
    });
    expect(knowledgeWrite(original, 'Säume', '<p><br></p>', [], []).notes).toBeNull();
  });

  it('stages the exact originals for all supported types and thumbnails only the PDF', async () => {
    const pdf = new File(['pdf'], 'Merkblatt.pdf');
    const jpg = new File(['jpeg'], 'Nahaufnahme.JPG');
    const png = new File(['png'], 'Skizze.png');
    vi.mocked(saveFileToDisk)
      .mockResolvedValueOnce('/data/knowledge/a.pdf')
      .mockResolvedValueOnce('/data/knowledge/b.jpg')
      .mockResolvedValueOnce('/data/knowledge/c.png');
    vi.mocked(generatePdfThumbnail).mockResolvedValueOnce('/data/knowledge/a.thumb.png');
    await expect(stageKnowledgeFile(pdf)).resolves.toMatchObject({
      previewPath: '/data/knowledge/a.thumb.png',
    });
    await expect(stageKnowledgeFile(jpg)).resolves.toMatchObject({
      previewPath: null,
      displayName: 'Nahaufnahme.JPG',
    });
    await expect(stageKnowledgeFile(png)).resolves.toMatchObject({
      previewPath: null,
      displayName: 'Skizze.png',
    });
    expect(vi.mocked(saveFileToDisk).mock.calls).toEqual([
      [pdf, 'knowledge', 'pdf'],
      [jpg, 'knowledge', 'jpg'],
      [png, 'knowledge', 'png'],
    ]);
    expect(generatePdfThumbnail).toHaveBeenCalledExactlyOnceWith('/data/knowledge/a.pdf');
    await expect(stageKnowledgeFile(new File(['gif'], 'unsupported.gif'))).rejects.toThrow();
    expect(saveFileToDisk).toHaveBeenCalledTimes(3);
  });

  it('sends unchanged notes exactly as opened so an attachment-only save cannot erase remote metadata', () => {
    const originalNotes = '<p><br></p>';
    const opened = { ...original, notes: originalNotes };
    const write = knowledgeWrite(opened, opened.name, originalNotes, opened.files, []);
    expect(write.notes).toBe(originalNotes);
    expect(write.baseMetadata).toEqual({ name: opened.name, notes: originalNotes });
  });
});
