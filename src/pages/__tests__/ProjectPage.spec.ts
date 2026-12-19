/**
 * Tests für die ProjectPage.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import ProjectPage from 'src/pages/ProjectPage.vue';

vi.mock('src/components/projects/ProjectsList.vue', () => ({
  default: { name: 'ProjectsList', template: '<div class="prl-stub" />' },
}));
vi.mock('src/components/generic/GenericInputs.vue', () => ({
  default: {
    name: 'GenericInputs',
    props: ['modelValue', 'schema', 'title', 'loading'],
    emits: ['save', 'cancel', 'update:modelValue'],
    template: '<div class="gi-stub">{{ title }}</div>',
  },
}));
vi.mock('src/utils', () => ({ savePdfToDisk: vi.fn(), toBase64: vi.fn() }));
vi.mock('src/api/project', () => ({
  projectApi: {
    getAll: vi.fn().mockResolvedValue([]),
    save: vi.fn(),
    deleteProject: vi.fn(),
    deleteProjectPhoto: vi.fn(),
  },
}));
vi.mock('@tauri-apps/plugin-log', () => ({ debug: vi.fn(), error: vi.fn(), info: vi.fn() }));

const stubs = {
  'q-page': { template: '<div class="stub-page"><slot /></div>' },
  'q-page-sticky': { template: '<div class="stub-sticky"><slot /></div>' },
  'q-dialog': {
    props: ['modelValue'],
    template: '<div class="stub-dialog" :data-open="String(modelValue)"><slot /></div>',
  },
  'q-btn': {
    template: '<button class="stub-btn" @click="$emit(\'click\', $event)"><slot /></button>',
  },
};

describe('ProjectPage.vue', () => {
  beforeEach(() => setActivePinia(createPinia()));

  it('rendert die Liste und den Hinzufügen-Dialog', () => {
    const wrapper = mount(ProjectPage, { global: { stubs } });
    expect(wrapper.find('.prl-stub').exists()).toBe(true);
    expect(wrapper.find('.gi-stub').text()).toContain('Neues Projekt');
  });

  it('öffnet den Dialog beim Klick auf den FAB', async () => {
    const wrapper = mount(ProjectPage, { global: { stubs } });
    expect(wrapper.find('.stub-dialog').attributes('data-open')).toBe('false');
    await wrapper.find('.stub-btn').trigger('click');
    expect(wrapper.find('.stub-dialog').attributes('data-open')).toBe('true');
  });
});
