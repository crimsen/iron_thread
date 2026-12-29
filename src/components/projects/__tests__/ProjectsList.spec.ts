/**
 * Tests für die ProjectsList-Komponente.
 *
 * Prüft das Rendering der Projekt-Liste, den Ladezustand (isLoading)
 * und die Darstellung der Lade-Überlagerung (LoadingOverlay).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import ProjectsList from 'src/components/projects/ProjectsList.vue';
import { useProjectStore } from 'src/stores/projectStore';
import { useSettingsStore } from 'src/stores/settingsStore';
import type { Project } from 'src/types/extendenProject';

// Hilfsfunktion, um alle ausstehenden Mikrotasks zu leeren
function flushPromises() {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

// API-Mocks (für den Store) — Standard-Rückgabewert ist ein leeres Array
const { mockGetAll, mockSave, mockDelete } = vi.hoisted(() => ({
  mockGetAll: vi.fn().mockResolvedValue([] as Project[]),
  mockSave: vi.fn(),
  mockDelete: vi.fn(),
}));

vi.mock('src/api/project', () => ({
  projectApi: {
    getAll: mockGetAll,
    save: mockSave,
    deleteProject: mockDelete,
  },
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
  convertFileSrc: vi.fn((path: string) => `mock-${path}`),
}));

// GenericInputs und LoadingOverlay als Stub
vi.mock('src/components/generic/GenericInputs.vue', () => ({
  default: {
    name: 'GenericInputs',
    template: '<div class="stub-generic-inputs"><slot /></div>',
    props: ['modelValue', 'schema', 'title', 'deletable', 'loading'],
    emits: ['save', 'cancel', 'delete', 'update:modelValue'],
  },
}));

vi.mock('src/components/generic/LoadingOverlay.vue', () => ({
  default: {
    name: 'LoadingOverlay',
    template: '<div class="stub-loading-overlay" v-if="loading"><slot /></div>',
    props: ['loading', 'label'],
  },
}));

const sampleProjects: Project[] = [
  {
    id: '1',
    personId: null,
    folderId: null,
    name: 'Projekt A',
    size: 10,
    fabrics: [],
    patterns: [],
    fotoPaths: [],
    newFotoPaths: [],
    totalCosts: 5.5,
    fabricCosts: [],
  },
  {
    id: '2',
    personId: null,
    folderId: null,
    name: 'Projekt B',
    size: 20,
    fabrics: [],
    patterns: [],
    fotoPaths: [],
    newFotoPaths: [],
    totalCosts: 12.0,
    fabricCosts: [],
  },
];

const globalStubs = {
  stubs: {
    'q-card': { template: '<div class="stub-card"><slot /></div>' },
    'q-card-section': { template: '<div class="stub-section"><slot /></div>' },
    'q-img': { template: '<img class="stub-img" />' },
    'q-icon': { template: '<span class="stub-icon">{{ name }}</span>', props: ['name'] },
    'q-list': { template: '<div class="stub-list"><slot /></div>' },
    'q-item': { template: '<div class="stub-item"><slot /></div>' },
    'q-item-section': { template: '<div class="stub-section"><slot /></div>' },
    'q-item-label': { template: '<div class="stub-label"><slot /></div>' },
    'q-avatar': { template: '<div class="stub-avatar"><slot /></div>' },
    'q-btn-toggle': {
      name: 'QBtnToggle',
      props: ['modelValue', 'options'],
      emits: ['update:modelValue'],
      template: '<div class="stub-toggle" />',
    },
    'q-input': {
      template:
        '<div class="stub-input"><span class="stub-model">{{ modelValue }}</span><label>{{ label }}</label></div>',
      props: ['modelValue', 'label'],
    },
    'q-chip': {
      template: '<span class="stub-chip"><slot /></span>',
      props: ['color', 'text-color'],
    },
    'q-dialog': { template: '<div class="stub-dialog"><slot /></div>', props: ['modelValue'] },
  },
  directives: { ripple: { mounted: vi.fn() } },
};

describe('ProjectsList.vue', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    mockGetAll.mockResolvedValue([]);
    useSettingsStore().projectView = 'grid';
  });

  function mountSync() {
    return mount(ProjectsList, { global: globalStubs });
  }

  async function mountAndWait() {
    const wrapper = mount(ProjectsList, { global: globalStubs });
    await flushPromises();
    await wrapper.vm.$nextTick();
    return wrapper;
  }

  it('zeigt LoadingOverlay während isLoading true ist (noch keine Projekte)', async () => {
    mockGetAll.mockReturnValue(new Promise(() => {}));
    const wrapper = mountSync();
    const overlay = wrapper.findComponent({ name: 'LoadingOverlay' });
    expect(overlay.exists()).toBe(true);
    expect(overlay.props('loading')).toBe(true);
    expect(overlay.props('label')).toBe('Projekte werden geladen …');
  });

  it('zeigt KEIN LoadingOverlay wenn Projekte bereits geladen sind', async () => {
    const wrapper = await mountAndWait();
    const store = useProjectStore();
    store.projects = [...sampleProjects];
    store.isLoading = true;
    await wrapper.vm.$nextTick();
    const overlay = wrapper.findComponent({ name: 'LoadingOverlay' });
    // loading ist false, weil projects.length > 0
    expect(overlay.props('loading')).toBe(false);
  });

  it('rendert Projekte als ProjectCards nach erfolgreichem Laden', async () => {
    mockGetAll.mockResolvedValue(sampleProjects);
    const wrapper = await mountAndWait();
    expect(wrapper.text()).toContain('Projekt A');
    expect(wrapper.text()).toContain('Projekt B');
  });

  it('zeigt leere Liste wenn keine Projekte existieren', async () => {
    mockGetAll.mockResolvedValue([]);
    const wrapper = await mountAndWait();
    expect(wrapper.text()).not.toContain('Projekt A');
    expect(wrapper.text()).toContain('Noch keine Projekte angelegt');
  });

  it('ruft loadProjects in onBeforeMount auf', async () => {
    const loadSpy = vi.spyOn(useProjectStore(), 'loadProjects');
    mockGetAll.mockResolvedValue(sampleProjects);
    mount(ProjectsList, { global: globalStubs });
    await flushPromises();
    expect(loadSpy).toHaveBeenCalledTimes(1);
  });

  // ─── Master-Detail: Aktivierung und Auswahl ─────────────────

  it('leitet activate mit der Projekt-ID weiter', async () => {
    mockGetAll.mockResolvedValue(sampleProjects);
    const wrapper = await mountAndWait();

    await wrapper.find('.stub-card').trigger('click');

    expect(wrapper.emitted('activate')?.[0]).toEqual(['1']);
  });

  it('markiert die ausgewaehlte Karte ueber selectedId', async () => {
    mockGetAll.mockResolvedValue(sampleProjects);
    const wrapper = await mountAndWait();

    await wrapper.setProps({ selectedId: '2' });
    await wrapper.vm.$nextTick();

    const selected = wrapper.findAll('.selected-card');
    expect(selected).toHaveLength(1);
    expect(selected[0]!.text()).toContain('Projekt B');
  });

  it('nutzt ohne Split-View das urspruengliche Raster', async () => {
    mockGetAll.mockResolvedValue(sampleProjects);
    const wrapper = await mountAndWait();

    expect(wrapper.find('.col-md-4').exists()).toBe(true);
  });

  it('schaltet im Split-View auf col-12 col-lg-6', async () => {
    mockGetAll.mockResolvedValue(sampleProjects);
    const wrapper = await mountAndWait();

    await wrapper.setProps({ splitView: true });
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.col-12.col-lg-6').exists()).toBe(true);
  });

  // ─── Ansicht-Umschalter: Raster ↔ Liste ─────────────────────

  it('zeigt standardmaessig das Raster', async () => {
    mockGetAll.mockResolvedValue(sampleProjects);
    const wrapper = await mountAndWait();

    expect(wrapper.find('.col-md-4').exists()).toBe(true);
    expect(wrapper.find('.stub-list').exists()).toBe(false);
  });

  it('schaltet ueber den Umschalter auf die kompakte Liste um', async () => {
    mockGetAll.mockResolvedValue(sampleProjects);
    const wrapper = await mountAndWait();

    wrapper.findComponent({ name: 'QBtnToggle' }).vm.$emit('update:modelValue', 'list');
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-list').exists()).toBe(true);
    expect(wrapper.find('.col-md-4').exists()).toBe(false);
    expect(useSettingsStore().projectView).toBe('list');
  });

  it('leitet activate aus der Listenzeile weiter', async () => {
    mockGetAll.mockResolvedValue(sampleProjects);
    const wrapper = await mountAndWait();

    wrapper.findComponent({ name: 'QBtnToggle' }).vm.$emit('update:modelValue', 'list');
    await wrapper.vm.$nextTick();

    await wrapper.find('.stub-item').trigger('click');

    expect(wrapper.emitted('activate')?.[0]).toEqual(['1']);
  });

  it('markiert die ausgewaehlte Listenzeile ueber selectedId', async () => {
    mockGetAll.mockResolvedValue(sampleProjects);
    const wrapper = await mountAndWait();

    await wrapper.setProps({ selectedId: '2' });
    wrapper.findComponent({ name: 'QBtnToggle' }).vm.$emit('update:modelValue', 'list');
    await wrapper.vm.$nextTick();

    const selected = wrapper.findAll('.stub-item.selected-card');
    expect(selected).toHaveLength(1);
    expect(selected[0]!.text()).toContain('Projekt B');
  });

  // ─── Fokus-Navigation: ↑/↓ ──────────────────────────────────

  it('verschiebt den Fokus mit Pfeil runter/hoch', async () => {
    mockGetAll.mockResolvedValue(sampleProjects);
    const wrapper = mount(ProjectsList, { global: globalStubs, attachTo: document.body });
    await flushPromises();
    await wrapper.vm.$nextTick();

    const cards = wrapper.findAll('[data-focusable-card]');
    expect(cards).toHaveLength(2);

    (cards[0]!.element as HTMLElement).focus();
    await cards[0]!.trigger('keydown', { key: 'ArrowDown' });
    expect(document.activeElement).toBe(cards[1]!.element);

    await cards[1]!.trigger('keydown', { key: 'ArrowUp' });
    expect(document.activeElement).toBe(cards[0]!.element);

    wrapper.unmount();
  });
});
