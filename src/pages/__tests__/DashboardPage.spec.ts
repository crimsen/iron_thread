/**
 * Tests f\u00fcr die DashboardPage-Komponente.
 *
 * Pr\u00fcft die korrekte Typ-Zuweisung von `fileData` beim Speichern von Projekten,
 * insbesondere dass ein einzelner Base64-String in ein Array `string[]` verpackt wird,
 * wie im Typ `Project.fileData` definiert.
 * Zus\u00e4tzlich wird die Navigation bei Klick auf klickbare Dashboard-Elemente getestet.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import { createRouter, createWebHistory } from 'vue-router';
import type { Router } from 'vue-router';

vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((path: string) => `mock-${path}`),
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

vi.mock('src/components/generic/GenericInputs.vue', () => ({
  default: {
    name: 'GenericInputs',
    template: '<div class="generic-inputs-stub"><slot /></div>',
  },
}));

vi.mock('src/stores/fabricStore', () => ({
  useFabricStore: vi.fn(() => ({
    fabrics: [],
    loadFabrics: vi.fn(),
    saveFabric: vi.fn(),
  })),
}));

vi.mock('src/stores/patternStore', () => ({
  usePatternStore: vi.fn(() => ({
    patterns: [],
    loadPatterns: vi.fn(),
    savePattern: vi.fn(),
  })),
}));

vi.mock('src/stores/projectStore', () => ({
  useProjectStore: vi.fn(() => ({
    projects: [],
    loadProjects: vi.fn(),
    saveProject: vi.fn(),
  })),
}));

vi.mock('src/utils', () => ({
  toBase64: vi.fn(),
}));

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
      'q-btn': { template: '<button><slot /></button>' },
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

  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    testRouter = createTestRouter();
  });

  const createGlobalMountOptions = () => ({
    ...globalStubs,
    plugins: [testRouter],
  });

  it('setzt project.fileData als Array mit einem Base64-Eintrag, wenn ein File uebergeben wird', async () => {
    const { toBase64 } = await import('src/utils');
    const mockBase64DataUrl = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAA';
    const mockBase64Payload = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAA';
    vi.mocked(toBase64).mockResolvedValue(mockBase64DataUrl);
    const wrapper = mount(
      (await import('src/pages/DashboardPage.vue')).default,
      { global: createGlobalMountOptions() },
    );
    const project = {
      id: -1, name: 'Test Project', size: null, fabrics: [], patterns: [],
      fotoPaths: [], fileData: [] as string[], totalCosts: null, fabricCosts: [],
    };
    const mockFile = new File(['fake-content'], 'test.png', { type: 'image/png' });
    await (wrapper.vm as any).saveProject(project, mockFile);
    expect(toBase64).toHaveBeenCalledTimes(1);
    expect(toBase64).toHaveBeenCalledWith(mockFile);
    expect(project.fileData).toEqual([mockBase64Payload]);
    expect(Array.isArray(project.fileData)).toBe(true);
    expect(project.fileData.length).toBe(1);
    expect(project.fileData[0]).toBe(mockBase64Payload);
  });
  it('setzt project.fileData NICHT, wenn kein File uebergeben wird', async () => {
    const wrapper = mount(
      (await import('src/pages/DashboardPage.vue')).default,
      { global: createGlobalMountOptions() },
    );
    const project = {
      id: -1, name: 'Test Project', size: null, fabrics: [], patterns: [],
      fotoPaths: [], fileData: [] as string[], totalCosts: null, fabricCosts: [],
    };
    await (wrapper.vm as any).saveProject(project);
    expect(project.fileData).toEqual([]);
  });

  it('setzt fabric.fileData als String (kein Array), wenn ein File uebergeben wird', async () => {
    const { toBase64 } = await import('src/utils');
    const mockBase64DataUrl = 'data:image/png;base64,ZGF0YQ==';
    const mockBase64Payload = 'ZGF0YQ==';
    vi.mocked(toBase64).mockResolvedValue(mockBase64DataUrl);
    const wrapper = mount(
      (await import('src/pages/DashboardPage.vue')).default,
      { global: createGlobalMountOptions() },
    );
    const fabric = {
      id: -1, name: 'Test Fabric', length: null, width: null, costs: null,
      producer: '', kindOfFabricId: null, dateOfPurchase: null, fotoPath: null,
      projects: [], fileData: null as string | null,
    };
    const mockFile = new File(['data'], 'test.png', { type: 'image/png' });
    await (wrapper.vm as any).saveFabric(fabric, mockFile);
    expect(toBase64).toHaveBeenCalledTimes(1);
    expect(fabric.fileData).toBe(mockBase64Payload);
    expect(typeof fabric.fileData).toBe('string');
  });

  describe('Navigation bei Klick auf Dashboard-Elemente', () => {
    const mockPush = vi.fn();

    beforeEach(() => {
      testRouter.push = mockPush;
    });

    it('navigiert zu /fabrics, wenn auf die Fabrics-Statistik-Kachel geklickt wird', async () => {
      const wrapper = mount(
        (await import('src/pages/DashboardPage.vue')).default,
        { global: createGlobalMountOptions() },
      );
      const statCards = wrapper.findAll('.stat-card');
      expect(statCards.length).toBeGreaterThanOrEqual(3);
      await statCards[0]!.trigger('click');
      expect(mockPush).toHaveBeenCalledWith('/fabrics');
    });

    it('navigiert zu /patterns, wenn auf die Patterns-Statistik-Kachel geklickt wird', async () => {
      const wrapper = mount(
        (await import('src/pages/DashboardPage.vue')).default,
        { global: createGlobalMountOptions() },
      );
      const statCards = wrapper.findAll('.stat-card');
      await statCards[1]!.trigger('click');
      expect(mockPush).toHaveBeenCalledWith('/patterns');
    });

    it('navigiert zu /projects, wenn auf die Projects-Statistik-Kachel geklickt wird', async () => {
      const wrapper = mount(
        (await import('src/pages/DashboardPage.vue')).default,
        { global: createGlobalMountOptions() },
      );
      const statCards = wrapper.findAll('.stat-card');
      await statCards[2]!.trigger('click');
      expect(mockPush).toHaveBeenCalledWith('/projects');
    });

    it('navigiert zu /fabrics ueber navigateTo-Aufruf', async () => {
      const wrapper = mount(
        (await import('src/pages/DashboardPage.vue')).default,
        { global: createGlobalMountOptions() },
      );
      (wrapper.vm as any).navigateTo('/fabrics');
      expect(mockPush).toHaveBeenCalledWith('/fabrics');
    });

    it('navigiert zu /projects ueber navigateTo-Aufruf', async () => {
      const wrapper = mount(
        (await import('src/pages/DashboardPage.vue')).default,
        { global: createGlobalMountOptions() },
      );
      (wrapper.vm as any).navigateTo('/projects');
      expect(mockPush).toHaveBeenCalledWith('/projects');
    });
  });
  });