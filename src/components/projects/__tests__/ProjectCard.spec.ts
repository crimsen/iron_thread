/**
 * Tests für die ProjectCard-Komponente.
 *
 * Prüft das Rendering, die `activate`-Meldung (Klick/Tastatur), die
 * `selected`-Markierung und die `readonly`-Sperre. Die Löschbestätigung liegt
 * jetzt in ProjectPage.vue und wird dort getestet.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import ProjectCard from 'src/components/projects/ProjectCard.vue';
import type { Project } from 'src/types/extendenProject';

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
  convertFileSrc: vi.fn((path: string) => `mock-${path}`),
}));

const sampleProject: Project = {
  id: '1',
  personId: null,
  folderId: null,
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
    'q-card': { template: '<div class="stub-card"><slot /></div>' },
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

  // ─── Aktivierung (activate) ──────────────────────────────────

  it('emittiert activate mit der Projekt-ID beim Kartenklick', async () => {
    const wrapper = mount(ProjectCard, {
      props: { project: { ...sampleProject, id: '7' }, readonly: false },
      global: globalStubs,
    });

    await wrapper.find('.stub-card').trigger('click');

    expect(wrapper.emitted('activate')?.[0]).toEqual(['7']);
  });

  it('emittiert KEIN activate bei readonly=true', async () => {
    const wrapper = mount(ProjectCard, {
      props: { project: sampleProject, readonly: true },
      global: globalStubs,
    });

    await wrapper.find('.stub-card').trigger('click');

    expect(wrapper.emitted('activate')).toBeUndefined();
  });

  it('emittiert activate bei Enter und Space (Tastatur)', async () => {
    const wrapper = mount(ProjectCard, {
      props: { project: { ...sampleProject, id: '9' }, readonly: false },
      global: globalStubs,
    });

    const card = wrapper.find('.stub-card');
    await card.trigger('keydown', { key: 'Enter' });
    await card.trigger('keydown', { key: ' ' });

    expect(wrapper.emitted('activate')).toEqual([['9'], ['9']]);
  });

  it('ist fokussierbar und als Button ausgezeichnet', () => {
    const wrapper = mount(ProjectCard, {
      props: { project: sampleProject, readonly: false },
      global: globalStubs,
    });

    const card = wrapper.find('[role="button"]');
    expect(card.exists()).toBe(true);
    expect(card.attributes('tabindex')).toBe('0');
  });

  // ─── Auswahl-Markierung ─────────────────────────────────────

  it('markiert die ausgewählte Karte', () => {
    const wrapper = mount(ProjectCard, {
      props: { project: sampleProject, readonly: false, selected: true },
      global: globalStubs,
    });

    expect(wrapper.find('.selected-card').exists()).toBe(true);
  });

  it('markiert eine nicht ausgewählte Karte nicht', () => {
    const wrapper = mount(ProjectCard, {
      props: { project: sampleProject, readonly: false, selected: false },
      global: globalStubs,
    });

    expect(wrapper.find('.selected-card').exists()).toBe(false);
  });
});
