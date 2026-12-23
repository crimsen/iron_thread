/**
 * @file projectStore.ts
 *
 * Pinia-Store für Projekt-Daten.
 * Verwaltet den Zustand aller Projekte (laden, speichern, löschen)
 * und stellt ein `isLoading`-Flag bereit, das von UI-Komponenten
 * für Lade-Animationen verwendet werden kann.
 *
 * Das `isLoading`-Flag wird vor asynchronen Operationen auf `true`
 * gesetzt und im `finally`-Block wieder auf `false` zurückgesetzt.
 * So können LoadingOverlay/LoadingSpinner-Komponenten sowohl die
 * Base64-Konvertierung von Fotos als auch den Backend-Aufruf abdecken.
 */
import { acceptHMRUpdate, defineStore } from 'pinia';
import { projectApi } from 'src/api/project';
import type { Project } from 'src/types/extendenProject';
import { debug, error, info } from '@tauri-apps/plugin-log';
import { useFabricXProject } from './fabricXProject';

export const useProjectStore = defineStore('projectStore', {
  state: () => ({
    /** Array aller geladenen Projekte */
    projects: [] as Project[],
    /** Flag, ob gerade eine asynchrone Operation läuft (Laden, Speichern, Löschen) */
    isLoading: false,
    /** Ob die Projekte bereits einmal geladen wurden (verhindert unnötiges Neuladen). */
    loaded: false,
    /** Fehlermeldung der letzten fehlgeschlagenen Operation, oder null */
    hasError: null as string | null,
  }),
  actions: {
    /**
     * Lädt alle Projekte aus dem Backend.
     * Setzt isLoading vor dem Aufruf auf true und nach Abschluss (oder Fehler) zurück.
     * Ohne `force` wird nur beim ersten Mal geladen.
     */
    async loadProjects(force = false) {
      if (this.loaded && !force) return;
      this.isLoading = true;
      await debug('loading Projects');
      try {
        await debug('waiting for Projects');
        this.projects = await projectApi.getAll();
        this.loaded = true;
      } catch (err) {
        this.hasError = err as string;
        await error(this.hasError);
      } finally {
        await debug('finish loading Projects');
        this.isLoading = false;
      }
    },
    /**
     * Speichert ein Projekt (anlegen oder aktualisieren).
     * Setzt isLoading vor dem Aufruf auf true und nach Abschluss (oder Fehler) zurück.
     *
     * @param project - Das zu speichernde Projekt (mit ID -1 für neue Projekte)
     */
    async saveProject(project: Project) {
      this.isLoading = true;
      await debug(`save Project ${JSON.stringify(project)}`);
      try {
        await debug('wait to save Project');
        const _project = await projectApi.save(project);
        await info(`project is ${JSON.stringify(_project)}`);
        const idx = this.projects.findIndex((p) => p.id == _project.id);
        if (idx > -1) {
          this.projects[idx] = _project;
        } else {
          this.projects.push(_project);
        }
        await useFabricXProject().loadingFabricXProject(true);
      } catch (err) {
        this.hasError = err as string;
        await error(this.hasError);
      } finally {
        await debug('finish save Project');
        this.isLoading = false;
      }
    },
    /**
     * Löscht ein Projekt aus dem Backend und der lokalen Liste.
     * Setzt isLoading vor dem Aufruf auf true und nach Abschluss (oder Fehler) zurück.
     *
     * @param project - Das zu löschende Projekt
     */
    async deleteProject(project: Project) {
      this.isLoading = true;
      await debug(`delete Project ${project.id}`);
      try {
        await projectApi.deleteProject(project);
        this.projects = this.projects.filter((p) => p.id !== project.id);
        await info(`deleted project ${project.id}`);
        await useFabricXProject().loadingFabricXProject(true);
      } catch (err) {
        this.hasError = err as string;
        await error(this.hasError);
      } finally {
        this.isLoading = false;
      }
    },
  },
});

if (import.meta.hot) {
  import.meta.hot.accept(acceptHMRUpdate(useProjectStore, import.meta.hot));
}
