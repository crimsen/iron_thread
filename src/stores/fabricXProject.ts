import { error, info } from '@tauri-apps/plugin-log';
import { defineStore, acceptHMRUpdate } from 'pinia';
import { fabricXProjectApi } from 'src/api/fabricXProject';
import type { FabricXProject } from 'src/types/fabricXProject';

export const useFabricXProject = defineStore('fabricXProjectStore', {
  state: () => ({
    fabricXProjects: new Map<{ fabricId: number; projectId: number }, number | null>(),
    isLoading: false,
    /** Whether the usage data was loaded at least once (avoids redundant reloads). */
    loaded: false,
    hasError: null as string | null,
  }),
  getters: {
    /**
     * Berechnet die insgesamt verbrauchte Stoffmenge für eine bestimmte Fabric-ID.
     *
     * Durchläuft alle Einträge im `fabricXProjects`-Map, filtert nach der
     * übergebenen `fabricId` und summiert die `fabricLength`-Werte auf.
     *
     * @param {number} fabricId - Die ID des Stoffes, für den der Verbrauch ermittelt werden soll.
     * @returns {number} Die summierte verbrauchte Länge in Metern. 0, wenn keine Einträge existieren.
     */
    getUsageByFabricId:
      (state) =>
      (fabricId: number): number => {
        let totalUsed = 0;
        state.fabricXProjects.forEach((fabricLength, key) => {
          if (key.fabricId === fabricId && fabricLength !== null) {
            totalUsed += fabricLength;
          }
        });
        return totalUsed;
      },
  },
  actions: {
    async loadingFabricXProject(force = false) {
      if (this.loaded && !force) return;
      this.isLoading = true;
      try {
        const projectsArray = await fabricXProjectApi.getAll();
        this.fabricXProjects = new Map(
          projectsArray.map((project) => [
            { fabricId: project.fabricId, projectId: project.projectId },
            project.fabricLength,
          ]),
        );
        this.loaded = true;
      } catch (err) {
        this.hasError = err as string;
        await error(this.hasError);
      } finally {
        this.isLoading = false;
      }
    },
    async saveFabricXProject(fabricXProject: FabricXProject) {
      this.isLoading = true;
      try {
        const savedProject = await fabricXProjectApi.save(fabricXProject);
        await info(`savedProjec: ${JSON.stringify(savedProject)}`);
        // const key = { fabricId: savedProject.fabricId, projectId: savedProject.projectId };

        // this.fabricXProjects.set(key, savedProject.fabricLength);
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
  import.meta.hot.accept(acceptHMRUpdate(useFabricXProject, import.meta.hot));
}
