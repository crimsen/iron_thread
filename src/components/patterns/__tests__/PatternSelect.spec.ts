/**
 * Tests für die PatternSelect-Komponente.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import PatternSelect from 'src/components/patterns/PatternSelect.vue';

vi.mock('src/api/pattern', () => ({
  patternApi: {
    getAll: vi.fn().mockResolvedValue([
      { id: 1, name: 'Kleid', designer: 'Anna', price: null, projects: [], filePath: null },
      { id: 2, name: 'Hose', designer: 'Ben', price: null, projects: [], filePath: null },
    ]),
    save: vi.fn(),
    deletePattern: vi.fn(),
  },
}));
vi.mock('@tauri-apps/plugin-log', () => ({ debug: vi.fn(), error: vi.fn(), info: vi.fn() }));

const stubs = {
  'q-select': {
    name: 'QSelect',
    props: ['options', 'modelValue'],
    emits: ['filter', 'update:modelValue'],
    template: '<div class="stub-select" :data-count="options ? options.length : 0" />',
  },
};

function flushPromises() {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

describe('PatternSelect.vue', () => {
  beforeEach(() => setActivePinia(createPinia()));

  it('lädt Patterns und übergibt sie als Optionen', async () => {
    const wrapper = mount(PatternSelect, { props: { modelValue: [] }, global: { stubs } });
    await flushPromises();
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.stub-select').attributes('data-count')).toBe('2');
  });

  it('filtert nach Name oder Designer', async () => {
    const wrapper = mount(PatternSelect, { props: { modelValue: [] }, global: { stubs } });
    await flushPromises();

    wrapper.findComponent({ name: 'QSelect' }).vm.$emit('filter', 'Ben', (cb: () => void) => cb());
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-select').attributes('data-count')).toBe('1');
  });
});
