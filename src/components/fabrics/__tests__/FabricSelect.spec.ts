/**
 * Tests für die FabricSelect-Komponente.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import FabricSelect from 'src/components/fabrics/FabricSelect.vue';
import type { Fabric } from 'src/types/extendedFabric';

vi.mock('src/api/fabric', () => ({
  fabricApi: {
    getAll: vi.fn().mockResolvedValue([
      {
        id: '1',
        name: 'Baumwolle',
        length: 1,
        width: 1,
        costs: 1,
        totalCosts: null,
        hidden: false,
        producer: null,
        kindOfFabricId: '1',
        dateOfPurchase: null,
        fotoPath: null,
        newFotoPath: null,
        folderId: null,
        projects: [],
      },
      {
        id: '2',
        name: 'Leinen',
        length: 1,
        width: 1,
        costs: 1,
        totalCosts: null,
        hidden: false,
        producer: null,
        kindOfFabricId: '1',
        dateOfPurchase: null,
        fotoPath: null,
        newFotoPath: null,
        folderId: null,
        projects: [],
      },
    ] as Fabric[]),
    save: vi.fn(),
    deleteFabric: vi.fn(),
    getHidden: vi.fn().mockResolvedValue([]),
    restoreFabric: vi.fn(),
    purgeHiddenUnused: vi.fn().mockResolvedValue(0),
  },
}));
vi.mock('@tauri-apps/plugin-log', () => ({ debug: vi.fn(), error: vi.fn(), info: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
  convertFileSrc: vi.fn((p: string) => p),
}));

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

describe('FabricSelect.vue', () => {
  beforeEach(() => setActivePinia(createPinia()));

  it('lädt Stoffe und blendet verbotene Stoffe aus', async () => {
    const wrapper = mount(FabricSelect, {
      props: { modelValue: [], forbiddenToShow: ['2'] },
      global: { stubs },
    });
    await flushPromises();
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.stub-select').attributes('data-count')).toBe('1');
  });

  it('filtert nach Name', async () => {
    const wrapper = mount(FabricSelect, {
      props: { modelValue: [] },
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
