import { invoke } from '@tauri-apps/api/core';
import type { Project } from 'src/types/extendenProject';

export const projectApi = {
  async getAll(): Promise<Project[]> {
    return await invoke<Project[]>('get_projects');
  },
  async save(project: Project): Promise<Project> {
    if (typeof project.id != 'number') project.id = -1;
    const _project = await invoke<Project>('save_project', { projectData: project });
    return _project;
  },
  async deleteProject(project: Project): Promise<number | undefined> {
    try {
      const retVal: number = await invoke('delete_project', { projectId: project.id });
      return retVal;
    } catch (e) {
      console.error('Fehler beim Löschen:', e);
    }
  },
  async deleteProjectPhoto(filePath: string): Promise<void> {
    try {
      await invoke('delete_project_photo', { filePath });
    } catch (e) {
      console.error('Fehler beim Löschen des Fotos:', e);
    }
  },
};
