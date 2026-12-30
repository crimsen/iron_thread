/**
 * Tests für die KindOfFabricSelect-Komponente.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import KindOfFabricSelect from 'src/components/kindOfFabric/KindOfFabricSelect.vue';

vi.mock('src/api/kindOfFabric', () => ({
  kindOfFabricApi: {
    getAll: vi.fn().mockResolvedValue([
      { id: '1', name: 'Baumwolle' },
      { id: '2', name: 'Leinen' },
    ]),
    save: vi.fn(),
    deleteKindOfFabric: vi.fn(),
  },
}));
vi.mock('@tauri-apps/plugin-log', () => ({ debug: vi.fn(), error: vi.fn(), info: vi.fn() }));

const stubs = {
  'q-select': {
    name: 'QSelect',
    props: ['options', 'modelValue', 'readonly'],
    emits: ['filter', 'update:modelValue'],
    template: '<div class="stub-select" :data-count="options ? options.length : 0" />',
  },
};

function flushPromises() {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

describe('KindOfFabricSelect.vue', () => {
  beforeEach(() => setActivePinia(createPinia()));

  it('lädt die Stoffarten und übergibt sie als Optionen', async () => {
    const wrapper = mount(KindOfFabricSelect, {
      props: { modelValue: null },
      global: { stubs },
    });
    await flushPromises();
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.stub-select').attributes('data-count')).toBe('2');
  });

  it('filtert die Optionen nach Eingabe', async () => {
    const wrapper = mount(KindOfFabricSelect, {
      props: { modelValue: null },
      global: { stubs },
    });
    await flushPromises();

    wrapper
      .findComponent({ name: 'QSelect' })
      .vm.$emit('filter', 'Leinen', (cb: () => void) => cb());
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-select').attributes('data-count')).toBe('1');
  });
});
