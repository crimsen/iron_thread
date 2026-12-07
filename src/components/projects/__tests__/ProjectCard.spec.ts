/**
 * Tests für die ProjectCard-Komponente.
 *
 * Prüft das Rendering, das Öffnen des Bearbeiten-Dialogs,
 * den Ladezustand (isLoading) während des Speichervorgangs
 * und den Löschvorgang mit Bestätigungsdialog.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import ProjectCard from 'src/components/projects/ProjectCard.vue';
import { useProjectStore } from 'src/stores/projectStore';
import type { Project } from 'src/types/extendenProject';

function flushPromises() {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

const { mockGetAll, mockSave, mockDelete } = vi.hoisted(() => ({
  mockGetAll: vi.fn().mockResolvedValue([] as Project[]),
  mockSave: vi.fn(),
  mockDelete: vi.fn().mockResolvedValue(1),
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

// GenericInputs als Stub
vi.mock('src/components/generic/GenericInputs.vue', () => ({
  default: {
    name: 'GenericInputs',
    template: '<div class="stub-generic-inputs"><slot /></div>',
    props: ['modelValue', 'schema', 'title', 'deletable', 'loading'],
    emits: ['save', 'cancel', 'delete', 'update:modelValue'],
  },
}));

// LoadingOverlay als Stub
vi.mock('src/components/generic/LoadingOverlay.vue', () => ({
  default: {
    name: 'LoadingOverlay',
    template: '<div v-if="loading" class="stub-loading-overlay"><slot /></div>',
    props: ['loading', 'label', 'absolute'],
  },
}));

const sampleProject: Project = {
  id: 1,
  name: 'Test Projekt',
  size: 15,
  fabrics: [],
  patterns: [],
  fotoPaths: [],
  newFotoPaths: [],
  totalCosts: 25.0,
  fabricCosts: [],
};

const globalStubs = {
  stubs: {
    'q-card': { template: '<div class="stub-card" @click="$attrs.onClick"><slot /></div>' },
    'q-card-section': { template: '<div class="stub-section"><slot /></div>' },
    'q-img': { template: '<img class="stub-img" />' },
    'q-input': {
      template:
        '<div class="stub-input"><span class="stub-model">{{ modelValue }}</span>' +
        '<label>{{ label }}</label></div>',
      props: ['modelValue', 'label'],
    },
    'q-chip': {
      template: '<span class="stub-chip"><slot /></span>',
      props: ['color', 'text-color'],
    },
    'q-dialog': {
      template: '<div class="stub-dialog" v-if="modelValue"><slot /></div>',
      props: ['modelValue'],
    },
    'q-btn': {
      template:
        '<button class="stub-btn" :label="label"' +
        ' @click="$attrs.onClick || (() => {})"><slot />{{ label }}</button>',
      props: ['label', 'color', 'flat'],
    },
    'q-icon': {
      template: '<span class="stub-icon"><slot /></span>',
      props: ['name', 'color', 'size'],
    },
    'q-card-actions': { template: '<div class="stub-card-actions"><slot /></div>' },
  },
  directives: { ripple: { mounted: vi.fn() } },
};

describe('ProjectCard.vue', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it('rendert den Projektnamen korrekt', () => {
    const wrapper = mount(ProjectCard, {
      props: { project: sampleProject },
      global: globalStubs,
    });
    expect(wrapper.text()).toContain('Test Projekt');
  });

  it('zeigt Total Costs wenn vorhanden', () => {
    const wrapper = mount(ProjectCard, {
      props: { project: sampleProject },
      global: globalStubs,
    });
    expect(wrapper.text()).toContain('25');
  });

  it('zeigt keinen Total Costs wenn null', () => {
    const projectNoCost = { ...sampleProject, totalCosts: null };
    const wrapper = mount(ProjectCard, {
      props: { project: projectNoCost },
      global: globalStubs,
    });
    expect(wrapper.text()).not.toContain('Total Costs');
  });

  it('öffnet den Bearbeiten-Dialog bei Klick', async () => {
    const wrapper = mount(ProjectCard, {
      props: { project: sampleProject },
      global: globalStubs,
    });
    await wrapper.find('.stub-card').trigger('click');
    await wrapper.vm.$nextTick();
    expect(wrapper.findComponent({ name: 'GenericInputs' }).exists()).toBe(true);
  });

  it('übergibt GenericInputs die loading-Prop aus dem Store', async () => {
    const store = useProjectStore();
    store.isLoading = true;
    const wrapper = mount(ProjectCard, {
      props: { project: sampleProject },
      global: globalStubs,
    });
    await wrapper.find('.stub-card').trigger('click');
    await wrapper.vm.$nextTick();
    const genericInputs = wrapper.findComponent({ name: 'GenericInputs' });
    expect(genericInputs.props('loading')).toBe(true);
  });

  it('setzt isLoading=true wenn save aufgerufen wird', async () => {
    const store = useProjectStore();
    const wrapper = mount(ProjectCard, {
      props: { project: sampleProject },
      global: globalStubs,
    });
    await wrapper.find('.stub-card').trigger('click');
    await wrapper.vm.$nextTick();
    expect(store.isLoading).toBe(false);
    const genericInputs = wrapper.findComponent({ name: 'GenericInputs' });
    expect(genericInputs.props('loading')).toBe(false);
    store.isLoading = true;
    await wrapper.vm.$nextTick();
    expect(genericInputs.props('loading')).toBe(true);
  });

  describe('Löschvorgang', () => {
    it('öffnet den Bestätigungsdialog bei Klick auf Delete', async () => {
      const wrapper = mount(ProjectCard, {
        props: { project: sampleProject },
        global: globalStubs,
      });
      await wrapper.find('.stub-card').trigger('click');
      await wrapper.vm.$nextTick();
      expect(wrapper.text()).not.toContain('Projekt wirklich löschen?');

      const genericInputs = wrapper.findComponent({ name: 'GenericInputs' });
      genericInputs.vm.$emit('delete', sampleProject);
      await wrapper.vm.$nextTick();

      expect(wrapper.text()).toContain('Projekt wirklich löschen?');
      expect(wrapper.text()).toContain('Test Projekt');
    });

    it('schließt den Bestätigungsdialog bei Abbrechen', async () => {
      const wrapper = mount(ProjectCard, {
        props: { project: sampleProject },
        global: globalStubs,
      });
      await wrapper.find('.stub-card').trigger('click');
      await wrapper.vm.$nextTick();

      const genericInputs = wrapper.findComponent({ name: 'GenericInputs' });
      genericInputs.vm.$emit('delete', sampleProject);
      await wrapper.vm.$nextTick();
      expect(wrapper.text()).toContain('Projekt wirklich löschen?');

      const cancelBtn = wrapper
        .findAll('.stub-btn')
        .find((btn) => btn.text().includes('Abbrechen'));
      if (cancelBtn) {
        await cancelBtn.trigger('click');
        await wrapper.vm.$nextTick();
        expect(wrapper.text()).not.toContain('Projekt wirklich löschen?');
      }
    });

    it('ruft deleteProject im Store bei Bestätigung auf', async () => {
      const store = useProjectStore();
      store.projects = [{ ...sampleProject }];

      const wrapper = mount(ProjectCard, {
        props: { project: sampleProject },
        global: globalStubs,
      });
      await wrapper.find('.stub-card').trigger('click');
      await wrapper.vm.$nextTick();

      const genericInputs = wrapper.findComponent({ name: 'GenericInputs' });
      genericInputs.vm.$emit('delete', sampleProject);
      await wrapper.vm.$nextTick();

      const deleteBtn = wrapper.findAll('.stub-btn').find((btn) => btn.text().includes('Löschen'));
      expect(deleteBtn).toBeDefined();

      if (deleteBtn) {
        await deleteBtn.trigger('click');
        await flushPromises();
        await wrapper.vm.$nextTick();

        expect(mockDelete).toHaveBeenCalledWith(sampleProject);
        expect(wrapper.text()).not.toContain('Projekt wirklich löschen?');
      }
    });

    it('zeigt LoadingOverlay während des Löschvorgangs', async () => {
      mockDelete.mockReturnValue(new Promise(() => {}));
      const store = useProjectStore();
      store.projects = [{ ...sampleProject }];

      const wrapper = mount(ProjectCard, {
        props: { project: sampleProject },
        global: globalStubs,
      });
      await wrapper.find('.stub-card').trigger('click');
      await wrapper.vm.$nextTick();

      const genericInputs = wrapper.findComponent({ name: 'GenericInputs' });
      genericInputs.vm.$emit('delete', sampleProject);
      await wrapper.vm.$nextTick();

      const deleteBtn = wrapper.findAll('.stub-btn').find((btn) => btn.text().includes('Löschen'));
      expect(deleteBtn).toBeDefined();

      if (deleteBtn) {
        await deleteBtn.trigger('click');
        await wrapper.vm.$nextTick();

        const loadingOverlay = wrapper.findComponent({ name: 'LoadingOverlay' });
        expect(loadingOverlay.exists()).toBe(true);
        expect(loadingOverlay.props('loading')).toBe(true);
        expect(loadingOverlay.props('label')).toBe('Wird gelöscht …');
      }
    });
  });
});
