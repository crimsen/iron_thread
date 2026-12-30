import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { knowledgeApi } from 'src/api/knowledge';
import { useKnowledgeStore } from 'src/stores/knowledgeStore';
import type { Knowledge } from 'src/types/extendedKnowledge';

vi.mock('src/api/knowledge', () => ({
  knowledgeApi: {
    getKnowledge: vi.fn(),
    saveKnowledge: vi.fn(),
    attachKnowledgeFiles: vi.fn(),
    deleteKnowledge: vi.fn(),
  },
}));

const entry: Knowledge = {
  id: 'k1',
  name: 'Säume',
  notes: '<p>Notiz</p>',
  folderId: null,
  files: [],
};
const synced = {
  id: 'remote',
  path: '/data/knowledge/a.pdf',
  displayName: null,
  previewPath: null,
};

beforeEach(() => {
  vi.resetAllMocks();
  setActivePinia(createPinia());
});

describe('knowledge store', () => {
  it('keeps new remote attachments returned by an edit and supports title-only entries', async () => {
    const store = useKnowledgeStore();
    vi.mocked(knowledgeApi.getKnowledge).mockResolvedValueOnce([entry]);
    await store.loadKnowledge();
    const draft = {
      ...entry,
      name: 'Saum',
      notes: null,
      baseMetadata: { name: entry.name, notes: entry.notes },
    };
    const saved = { ...draft, files: [synced] };
    vi.mocked(knowledgeApi.saveKnowledge).mockResolvedValueOnce(saved);
    await store.saveKnowledge(draft);
    expect(store.entries).toEqual([saved]);
  });

  it('does not replace a completed mutation with a stale in-flight load', async () => {
    const store = useKnowledgeStore();
    let finish!: (entries: Knowledge[]) => void;
    vi.mocked(knowledgeApi.getKnowledge)
      .mockImplementationOnce(
        () =>
          new Promise<Knowledge[]>((resolve) => {
            finish = resolve;
          }),
      )
      .mockResolvedValueOnce([]);
    vi.mocked(knowledgeApi.deleteKnowledge).mockResolvedValueOnce(entry.id);
    const load = store.loadKnowledge();
    await store.deleteKnowledge(entry.id);
    finish([entry]);
    await load;
    expect(store.entries).toEqual([]);
    expect(knowledgeApi.getKnowledge).toHaveBeenCalledTimes(2);
  });

  it('keeps the authoritative title and notes when appending to a stale local entry', async () => {
    const store = useKnowledgeStore();
    vi.mocked(knowledgeApi.getKnowledge).mockResolvedValueOnce([entry]);
    await store.loadKnowledge();
    const files = [{ path: '/data/pattern/received.pdf' }];
    const server = {
      ...entry,
      name: 'Neuer Server-Titel',
      notes: '<p>Neue Notiz</p>',
      files: [synced],
    };
    vi.mocked(knowledgeApi.attachKnowledgeFiles).mockResolvedValueOnce(server);
    await expect(store.attachKnowledgeFiles(entry.id, files)).resolves.toEqual(server);
    expect(store.entries).toEqual([server]);
    expect(knowledgeApi.attachKnowledgeFiles).toHaveBeenCalledExactlyOnceWith(entry.id, files);
    expect(knowledgeApi.saveKnowledge).not.toHaveBeenCalled();
  });
});
