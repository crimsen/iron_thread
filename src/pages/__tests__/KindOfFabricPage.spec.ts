/**
 * Tests für die KindOfFabricPage.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, vi, beforeEach } from 'vitest';
import { mount } from '@vue/test-utils';
import KindOfFabricPage from 'src/pages/KindOfFabricPage.vue';

// Der Anlege-Dialog liegt in der Liste; die Seite öffnet ihn über deren Methode.
const { openAddDialog } = vi.hoisted(() => ({ openAddDialog: vi.fn() }));

vi.mock('src/components/kindOfFabric/KindOfFabricsList.vue', () => ({
  default: {
    name: 'KindOfFabricsList',
    template: '<div class="kol-stub" />',
    methods: { openAddDialog },
  },
}));

const stubs = {
  'q-page': { template: '<div class="stub-page"><slot /></div>' },
  'q-page-sticky': { template: '<div class="stub-sticky"><slot /></div>' },
  'q-btn': {
    template: '<button class="stub-btn" @click="$emit(\'click\', $event)"><slot /></button>',
  },
};

describe('KindOfFabricPage.vue', () => {
  beforeEach(() => openAddDialog.mockClear());

  it('rendert die Liste und einen Add-Button', () => {
    const wrapper = mount(KindOfFabricPage, { global: { stubs } });
    expect(wrapper.find('.kol-stub').exists()).toBe(true);
    expect(wrapper.find('.stub-btn').exists()).toBe(true);
  });

  it('öffnet über den Add-Button den Anlege-Dialog der Liste', async () => {
    const wrapper = mount(KindOfFabricPage, { global: { stubs } });
    await wrapper.find('.stub-btn').trigger('click');
    expect(openAddDialog).toHaveBeenCalled();
  });
});
