import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { knowledgeApi } from 'src/api/knowledge';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
beforeEach(() => vi.clearAllMocks());

describe('knowledge commands', () => {
  it('uses the camel-cased command arguments and returns the saved DTO', async () => {
    const data = {
      id: '',
      name: 'Säume',
      notes: null,
      folderId: 'f1',
      files: [],
      newFiles: [{ path: '/data/knowledge/1.pdf', displayName: 'Anleitung.pdf' }],
    };
    const saved = { ...data, id: 'k1' };
    vi.mocked(invoke)
      .mockResolvedValueOnce([saved])
      .mockResolvedValueOnce(saved)
      .mockResolvedValueOnce('k1');
    await expect(knowledgeApi.getKnowledge()).resolves.toEqual([saved]);
    await expect(knowledgeApi.saveKnowledge(data)).resolves.toEqual(saved);
    await expect(knowledgeApi.deleteKnowledge('k1')).resolves.toBe('k1');
    expect(vi.mocked(invoke).mock.calls).toEqual([
      ['get_knowledge'],
      ['save_knowledge', { knowledgeData: data }],
      ['delete_knowledge', { knowledgeId: 'k1' }],
    ]);
  });

  it('only sends the entry ID and new attachments when appending files', async () => {
    const newFiles = [{ path: '/data/pattern/handed-over.pdf' }];
    const updated = { id: 'k1', name: 'Neuer Server-Titel', notes: 'Neue Notiz' };
    vi.mocked(invoke).mockResolvedValueOnce(updated);
    await expect(knowledgeApi.attachKnowledgeFiles('k1', newFiles)).resolves.toEqual(updated);
    expect(invoke).toHaveBeenCalledExactlyOnceWith('attach_knowledge_files', {
      knowledgeId: 'k1',
      newFiles,
    });
  });
});
