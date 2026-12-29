import { invoke } from '@tauri-apps/api/core';
import type { Knowledge, KnowledgeWrite, NewKnowledgeFile } from 'src/types/extendedKnowledge';

export const knowledgeApi = {
  getKnowledge: () => invoke<Knowledge[]>('get_knowledge'),
  saveKnowledge: (knowledgeData: KnowledgeWrite) =>
    invoke<Knowledge>('save_knowledge', { knowledgeData }),
  attachKnowledgeFiles: (knowledgeId: string, newFiles: NewKnowledgeFile[]) =>
    invoke<Knowledge>('attach_knowledge_files', { knowledgeId, newFiles }),
  deleteKnowledge: (knowledgeId: string) => invoke<string>('delete_knowledge', { knowledgeId }),
};
