/**
 * Tests für die fabricXProjectStore (Pinia-Store).
 *
 * Deckt den Getter `getUsageByFabricId` ab, der die verbrauchte
 * Stoffmenge für eine bestimmte Fabric-ID berechnet.
 *
 * @vitest-environment happy-dom
 */
import { describe, it, expect, beforeEach } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';
import { useFabricXProject } from 'src/stores/fabricXProject';

describe('fabricXProjectStore', () => {
  beforeEach(() => {
    // Frische Pinia-Instanz für jeden Test
    setActivePinia(createPinia());
  });

  describe('getUsageByFabricId', () => {
    it('gibt 0 zurück, wenn keine Einträge für die fabricId existieren', () => {
      const store = useFabricXProject();
      const usage = store.getUsageByFabricId('1');
      expect(usage).toBe(0);
    });

    it('gibt die Summe aller fabricLength-Einträge für eine fabricId zurück', () => {
      const store = useFabricXProject();
      // Manuelles Befüllen des Stores mit Testdaten
      store.fabricXProjects.set({ fabricId: '1', projectId: '10' }, 1.5);
      store.fabricXProjects.set({ fabricId: '1', projectId: '11' }, 2.0);
      store.fabricXProjects.set({ fabricId: '2', projectId: '20' }, 3.0);

      const usage = store.getUsageByFabricId('1');
      // 1.5 + 2.0 = 3.5
      expect(usage).toBeCloseTo(3.5);
    });

    it('ignoriert fabricLength=null-Einträge bei der Summierung', () => {
      const store = useFabricXProject();
      store.fabricXProjects.set({ fabricId: '1', projectId: '10' }, null);
      store.fabricXProjects.set({ fabricId: '1', projectId: '11' }, 2.5);

      const usage = store.getUsageByFabricId('1');
      // null wird ignoriert → nur 2.5
      expect(usage).toBeCloseTo(2.5);
    });

    it('gibt 0 zurück, wenn nur null-Einträge existieren', () => {
      const store = useFabricXProject();
      store.fabricXProjects.set({ fabricId: '1', projectId: '10' }, null);
      store.fabricXProjects.set({ fabricId: '1', projectId: '11' }, null);

      const usage = store.getUsageByFabricId('1');
      expect(usage).toBe(0);
    });

    it('trennt Einträge verschiedener Fabric-IDs korrekt', () => {
      const store = useFabricXProject();
      store.fabricXProjects.set({ fabricId: '1', projectId: '10' }, 1.0);
      store.fabricXProjects.set({ fabricId: '2', projectId: '20' }, 2.0);
      store.fabricXProjects.set({ fabricId: '3', projectId: '30' }, 3.0);

      expect(store.getUsageByFabricId('1')).toBeCloseTo(1.0);
      expect(store.getUsageByFabricId('2')).toBeCloseTo(2.0);
      expect(store.getUsageByFabricId('3')).toBeCloseTo(3.0);
    });
  });
});
