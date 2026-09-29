/**
 * Tests für die DashboardPage-Komponente.
 *
 * Deckt ab:
 * - Korrekte Typ-Zuweisung von `fileData` beim Speichern von Projekten
 *   (einzelner Base64-String wird in ein Array `string[]` verpackt)
 * - Das Low-Stock-Widget: Bewertung anhand des RESTBESTANDS
 *   (Gesamtlänge − Verbrauch aus `fabric_x_project`) statt der Gesamtlänge,
 *   inkl. Sortierung und Darstellung (Warn-Icon, verbrauchte Menge, Restbestand)
 * - Navigation bei Klick auf klickbare Dashboard-Elemente (Router)
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { flushPromises, mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import { createRouter, createWebHistory } from 'vue-router';
import type { Router } from 'vue-router';
import type { Fabric } from 'src/types/extendedFabric';
import type { FabricXProject } from 'src/types/fabricXProject';
import type { Pattern } from 'src/types/extendedPattern';
import type { Project } from 'src/types/extendenProject';

// Tauri-APIs mocken, da sie in der Testumgebung nicht verfügbar sind
vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((path: string) => `mock-${path}`),
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

// GenericInputs als Stub, da es zu viele Abhängigkeiten hat
vi.mock('src/components/generic/GenericInputs.vue', () => ({
  default: {
    name: 'GenericInputs',
    template: '<div class="generic-inputs-stub"><slot /></div>',
  },
}));

/**
 * Mutierbare Store-Mocks, damit die Tests Testdaten injizieren können.
 *
 * `vi.hoisted` ist erforderlich, weil `vi.mock`-Factories an den Dateianfang
 * verschoben (gehoisted) werden und keine äußeren Variablen sehen dürfen.
 */
const fabricStoreMock = vi.hoisted(() => ({
  fabrics: [] as Fabric[],
  isLoading: false,
  isSaving: false,
  isDeleting: false,
  hasError: null as string | null,
  loadFabrics: vi.fn(async () => {}),
  saveFabric: vi.fn(async () => {}),
  deleteFabric: vi.fn(async () => {}),
}));

const patternStoreMock = vi.hoisted(() => ({
  patterns: [] as Pattern[],
  loadPatterns: vi.fn(async () => {}),
  savePattern: vi.fn(async () => {}),
}));

const projectStoreMock = vi.hoisted(() => ({
  projects: [] as Project[],
  loadProjects: vi.fn(async () => {}),
  saveProject: vi.fn(async () => {}),
}));

// API-Mock für fabric_x_project, damit der ECHTE fabricXProject-Store
// (inkl. Getter `getUsageByFabricId` und Lade-Action) mit Testdaten läuft.
const fabricXProjectApiMock = vi.hoisted(() => ({
  getAll: vi.fn(async (): Promise<FabricXProject[]> => []),
  save: vi.fn(async (fabricXProject: FabricXProject) => fabricXProject),
}));

// Stores mocken, um Datenbankzugriffe zu vermeiden
vi.mock('src/stores/fabricStore', () => ({
  useFabricStore: () => fabricStoreMock,
}));

vi.mock('src/stores/patternStore', () => ({
  usePatternStore: () => patternStoreMock,
}));

vi.mock('src/stores/projectStore', () => ({
  useProjectStore: () => projectStoreMock,
}));

vi.mock('src/api/fabricXProject', () => ({
  fabricXProjectApi: fabricXProjectApiMock,
}));

// Utils mocken
vi.mock('src/utils', () => ({
  toBase64: vi.fn(),
  savePdfToDisk: vi.fn(),
}));

/** Erzeugt einen Test-Router mit den Dashboard-Routen. */
const createTestRouter = (): Router => createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', name: 'dashboard', component: { template: '<div>Dashboard</div>' } },
    { path: '/fabrics', name: 'fabrics', component: { template: '<div>Fabrics</div>' } },
    { path: '/patterns', name: 'patterns', component: { template: '<div>Patterns</div>' } },
    { path: '/projects', name: 'projects', component: { template: '<div>Projects</div>' } },
  ],
});

describe('DashboardPage.vue', () => {
  /** Gemeinsame globale Stubs und Direktiven für alle Tests */
  const globalStubs = {
    stubs: {
      'q-page': { template: '<div><slot /></div>' },
      'q-card': { template: '<div :class="$attrs.class"><slot /></div>' },
      'q-card-section': { template: '<div><slot /></div>' },
      'q-img': { template: '<img class="stub-img" />' },
      'q-icon': { template: '<span class="stub-icon">{{ name }}</span>', props: ['name'] },
      'q-list': { template: '<div><slot /></div>' },
      'q-item': { template: '<div><slot /></div>' },
      'q-item-section': { template: '<div><slot /></div>' },
      'q-item-label': { template: '<span><slot /></span>' },
      'q-avatar': { template: '<div><slot /></div>' },
      'q-badge': { template: '<span><slot /></span>' },
      'q-btn': { template: '<button @click="$emit(\'click\')"><slot /></button>' },
      'q-tooltip': { template: '<span class="stub-tooltip"><slot /></span>' },
      'q-dialog': { template: '<div class="stub-dialog"><slot /></div>' },
      'q-page-sticky': { template: '<div><slot /></div>' },
      GenericInputs: true,
    },
    directives: {
      ripple: { mounted: vi.fn() },
    },
  };

  let testRouter: Router;

  /** Baut die globalen Mount-Optionen inkl. Test-Router. */
  const createGlobalMountOptions = () => ({
    ...globalStubs,
    plugins: [testRouter],
  });

  /** Mountet die DashboardPage mit Test-Router und wartet asynchrone Lade-Actions ab. */
  const mountDashboard = async () => {
    const wrapper = mount((await import('src/pages/DashboardPage.vue')).default, {
      global: createGlobalMountOptions(),
    });
    await flushPromises();
    return wrapper;
  };

  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    testRouter = createTestRouter();
    // Standard: leere Daten in allen Mocks
    fabricStoreMock.fabrics = [];
    patternStoreMock.patterns = [];
    projectStoreMock.projects = [];
    fabricXProjectApiMock.getAll.mockResolvedValue([]);
  });

  describe('saveProject / saveFabric', () => {
    it('setzt project.fileData als Array mit einem Base64-Eintrag, wenn ein File übergeben wird', async () => {
      // Arrange
      const { toBase64 } = await import('src/utils');
      const mockBase64DataUrl = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAA';
      const mockBase64Payload = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAA';
      vi.mocked(toBase64).mockResolvedValue(mockBase64DataUrl);

      const wrapper = await mountDashboard();

      // Act – simuliere ein Project-Objekt
      const project = {
        id: -1,
        name: 'Test Project',
        size: null,
        fabrics: [],
        patterns: [],
        fotoPaths: [],
        fileData: [] as string[],
        totalCosts: null,
        fabricCosts: [],
      };

      // Erstelle ein Mock-File-Objekt
      const mockFile = new File(['fake-content'], 'test.png', { type: 'image/png' });

      // Rufe saveProject über die VM auf (in <script setup> sind alle top-level Bindungen verfügbar)
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      await (wrapper.vm as any).saveProject(project, mockFile);

      // Assert – fileData muss ein Array mit genau einem Element sein
      expect(toBase64).toHaveBeenCalledTimes(1);
      expect(toBase64).toHaveBeenCalledWith(mockFile);
      expect(project.fileData).toEqual([mockBase64Payload]);
      expect(Array.isArray(project.fileData)).toBe(true);
      expect(project.fileData.length).toBe(1);
      expect(project.fileData[0]).toBe(mockBase64Payload);
    });

    it('setzt project.fileData NICHT, wenn kein File übergeben wird', async () => {
      // Arrange
      const wrapper = await mountDashboard();

      const project = {
        id: -1,
        name: 'Test Project',
        size: null,
        fabrics: [],
        patterns: [],
        fotoPaths: [],
        fileData: [] as string[],
        totalCosts: null,
        fabricCosts: [],
      };

      // Act – rufe saveProject ohne File auf
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      await (wrapper.vm as any).saveProject(project);

      // Assert – fileData sollte unverändert bleiben (leeres Array)
      expect(project.fileData).toEqual([]);
    });

    it('setzt fabric.fileData als String (kein Array), wenn ein File übergeben wird', async () => {
      // Arrange
      const { toBase64 } = await import('src/utils');
      const mockBase64DataUrl = 'data:image/png;base64,ZGF0YQ==';
      const mockBase64Payload = 'ZGF0YQ==';
      vi.mocked(toBase64).mockResolvedValue(mockBase64DataUrl);

      const wrapper = await mountDashboard();

      const fabric = {
        id: -1,
        name: 'Test Fabric',
        length: null,
        width: null,
        costs: null,
        producer: '',
        kindOfFabricId: null,
        dateOfPurchase: null,
        fotoPath: null,
        projects: [],
        fileData: null as string | null,
      };

      const mockFile = new File(['data'], 'test.png', { type: 'image/png' });

      // Act
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      await (wrapper.vm as any).saveFabric(fabric, mockFile);

      // Assert – fabric.fileData bleibt ein einzelner String
      expect(toBase64).toHaveBeenCalledTimes(1);
      expect(fabric.fileData).toBe(mockBase64Payload);
      expect(typeof fabric.fileData).toBe('string');
    });
  });

  describe('Navigation bei Klick auf Dashboard-Elemente', () => {
    const mockPush = vi.fn();

    beforeEach(() => {
      testRouter.push = mockPush;
    });

    it('navigiert zu /fabrics, wenn auf die Fabrics-Statistik-Kachel geklickt wird', async () => {
      const wrapper = await mountDashboard();
      const statCards = wrapper.findAll('.stat-card');
      expect(statCards.length).toBeGreaterThanOrEqual(3);
      await statCards[0]!.trigger('click');
      expect(mockPush).toHaveBeenCalledWith('/fabrics');
    });

    it('navigiert zu /patterns, wenn auf die Patterns-Statistik-Kachel geklickt wird', async () => {
      const wrapper = await mountDashboard();
      const statCards = wrapper.findAll('.stat-card');
      await statCards[1]!.trigger('click');
      expect(mockPush).toHaveBeenCalledWith('/patterns');
    });

    it('navigiert zu /projects, wenn auf die Projects-Statistik-Kachel geklickt wird', async () => {
      const wrapper = await mountDashboard();
      const statCards = wrapper.findAll('.stat-card');
      await statCards[2]!.trigger('click');
      expect(mockPush).toHaveBeenCalledWith('/projects');
    });

    it('navigiert zu /fabrics ueber navigateTo-Aufruf', async () => {
      const wrapper = await mountDashboard();
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      (wrapper.vm as any).navigateTo('/fabrics');
      expect(mockPush).toHaveBeenCalledWith('/fabrics');
    });

    it('navigiert zu /projects ueber navigateTo-Aufruf', async () => {
      const wrapper = await mountDashboard();
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      (wrapper.vm as any).navigateTo('/projects');
      expect(mockPush).toHaveBeenCalledWith('/projects');
    });
  });

  describe('Low Stock Fabrics Widget', () => {
    /** Struktur eines berechneten Low-Stock-Eintrags (wie im Widget). */
    type LowStockTestEntry = {
      id: number;
      usedLength: number;
      remainingLength: number;
    };

    /** Hilfsfunktion zum Erzeugen gültiger Fabric-Objekte. */
    const createFabric = (overrides: Partial<Fabric> = {}): Fabric => ({
      id: 1,
      name: 'Test Fabric',
      length: 10.0,
      width: null,
      costs: null,
      producer: 'TestProducer',
      kindOfFabricId: null,
      dateOfPurchase: null,
      fotoPath: null,
      projects: [],
      fileData: null,
      ...overrides,
    });

    /** Liest den `lowStockFabrics`-Getter der Komponente (typisiert). */
    const getLowStockFabrics = (wrapper: { vm: unknown }): LowStockTestEntry[] =>
      (wrapper.vm as { lowStockFabrics: LowStockTestEntry[] }).lowStockFabrics;

    it('listet nur Stoffe auf, deren Restbestand (nach Verbrauch) knapp ist', async () => {
      // Arrange: fabricId 1 hat 9.5 m von 10 m verbraucht → Rest 0.5 m
      fabricStoreMock.fabrics = [
        createFabric({ id: 1, name: 'Knapper Stoff' }),
        createFabric({ id: 2, name: 'Voller Stoff' }),
      ];
      fabricXProjectApiMock.getAll.mockResolvedValue([
        { fabricId: 1, projectId: 7, fabricLength: 9.5 },
      ]);

      // Act
      const wrapper = await mountDashboard();

      // Assert
      const lowStock = getLowStockFabrics(wrapper);
      expect(lowStock).toHaveLength(1);
      expect(lowStock[0]?.id).toBe(1);
      expect(lowStock[0]?.usedLength).toBeCloseTo(9.5);
      expect(lowStock[0]?.remainingLength).toBeCloseTo(0.5);
      // Der ausreichend gefüllte Stoff taucht NICHT in der Low-Stock-Liste auf
      expect(lowStock.some((f) => f.id === 2)).toBe(false);
    });

    it('berücksichtigt den Verbrauch und nicht nur die Gesamtlänge', async () => {
      // Alter Fehler: length=10 war NICHT < 1.0 → Stoff wurde trotz fast
      // leerem Bestand nicht gelistet.
      fabricStoreMock.fabrics = [createFabric({ id: 3, name: 'Fast aufgebraucht', length: 10 })];
      fabricXProjectApiMock.getAll.mockResolvedValue([
        { fabricId: 3, projectId: 7, fabricLength: 9.8 },
      ]);

      // Act
      const wrapper = await mountDashboard();

      // Assert – Restbestand 0.2 m → muss gelistet werden
      const lowStock = getLowStockFabrics(wrapper);
      expect(lowStock).toHaveLength(1);
      expect(lowStock[0]?.remainingLength).toBeCloseTo(0.2);
    });

    it('erkennt Low Stock auch bei < 10 % Restbestand mit absolutem Rest über 0.5 m', async () => {
      // 20 m total, 18.5 m verbraucht → Rest 1.5 m = 7,5 % → Low Stock trotz > 0.5 m
      fabricStoreMock.fabrics = [createFabric({ id: 4, name: 'Prozentual knapp', length: 20 })];
      fabricXProjectApiMock.getAll.mockResolvedValue([
        { fabricId: 4, projectId: 7, fabricLength: 18.5 },
      ]);

      // Act
      const wrapper = await mountDashboard();

      // Assert
      const lowStock = getLowStockFabrics(wrapper);
      expect(lowStock).toHaveLength(1);
      expect(lowStock[0]?.remainingLength).toBeCloseTo(1.5);
    });

    it('zeigt KEINEN Stoff, dessen Restbestand ausreichend ist', async () => {
      // 20 m total, 2 m verbraucht → Rest 18 m → kein Low Stock
      fabricStoreMock.fabrics = [createFabric({ id: 5, name: 'Ausreichend', length: 20 })];
      fabricXProjectApiMock.getAll.mockResolvedValue([
        { fabricId: 5, projectId: 7, fabricLength: 2 },
      ]);

      // Act
      const wrapper = await mountDashboard();

      // Assert
      expect(getLowStockFabrics(wrapper)).toHaveLength(0);
      expect(wrapper.text()).toContain('All fabrics are well stocked!');
    });

    it('ignoriert Stoffe ohne Gesamtlänge (length = null)', async () => {
      fabricStoreMock.fabrics = [createFabric({ id: 6, name: 'Ohne Laenge', length: null })];
      fabricXProjectApiMock.getAll.mockResolvedValue([
        { fabricId: 6, projectId: 7, fabricLength: 0.1 },
      ]);

      // Act
      const wrapper = await mountDashboard();

      // Assert – ohne Gesamtlänge ist keine sinnvolle Bewertung möglich
      expect(getLowStockFabrics(wrapper)).toHaveLength(0);
    });

    it('sortiert die Liste nach dem kritischsten Restbestand (aufsteigend)', async () => {
      fabricStoreMock.fabrics = [
        createFabric({ id: 7, name: 'Mittellang', length: 5 }),
        createFabric({ id: 8, name: 'Kritisch', length: 3 }),
      ];
      fabricXProjectApiMock.getAll.mockResolvedValue([
        { fabricId: 7, projectId: 7, fabricLength: 4.6 }, // Rest 0.4 → Low Stock
        { fabricId: 8, projectId: 8, fabricLength: 2.7 }, // Rest 0.3 → kritischer
      ]);

      // Act
      const wrapper = await mountDashboard();

      // Assert
      const lowStock = getLowStockFabrics(wrapper);
      expect(lowStock.map((f: { id: number }) => f.id)).toEqual([8, 7]);
    });

    it('zeigt Warn-Icon, verbrauchte Menge und Restbestand im Widget an', async () => {
      fabricStoreMock.fabrics = [createFabric({ id: 1, name: 'Fast aufgebraucht' })];
      fabricXProjectApiMock.getAll.mockResolvedValue([
        { fabricId: 1, projectId: 7, fabricLength: 9.5 },
      ]);

      // Act
      const wrapper = await mountDashboard();

      // Assert – Warn-Icons: 1 im Section-Titel + 1 pro Low-Stock-Eintrag
      const warningIcons = wrapper.findAll('.stub-icon').filter((w) => w.text() === 'warning');
      expect(warningIcons.length).toBeGreaterThanOrEqual(2);

      // Verbrauchte Menge und Restbestand werden angezeigt
      expect(wrapper.text()).toContain('Used: 9.5 m');
      expect(wrapper.text()).toContain('0.5 m left');
    });

    it('zeigt die Anzahl der Low-Stock-Stoffe im Badge an', async () => {
      fabricStoreMock.fabrics = [
        createFabric({ id: 10, name: 'Stoff A', length: 4 }),
        createFabric({ id: 11, name: 'Stoff B', length: 3 }),
        createFabric({ id: 12, name: 'Stoff C', length: 8 }),
      ];
      fabricXProjectApiMock.getAll.mockResolvedValue([
        { fabricId: 10, projectId: 7, fabricLength: 3.9 }, // Rest 0.1 → Low Stock
        { fabricId: 11, projectId: 8, fabricLength: 2.8 }, // Rest 0.2 → Low Stock
        { fabricId: 12, projectId: 9, fabricLength: 1 }, //   Rest 7   → OK
      ]);

      // Act
      const wrapper = await mountDashboard();

      // Assert – Badge zeigt die Anzahl der knappen Stoffe (nicht alle 3)
      const badges = wrapper.findAll('span').filter((w) => w.text() === '2');
      expect(badges.length).toBeGreaterThanOrEqual(1);
    });
  });
});
