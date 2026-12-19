/**
 * Tests für die KindOfFabricPage.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import KindOfFabricPage from 'src/pages/KindOfFabricPage.vue';

vi.mock('src/components/kindOfFabric/KindOfFabricsList.vue', () => ({
  default: { name: 'KindOfFabricsList', template: '<div class="kol-stub" />' },
}));

const stubs = {
  'q-page': { template: '<div class="stub-page"><slot /></div>' },
  'q-page-sticky': { template: '<div class="stub-sticky"><slot /></div>' },
  'q-btn': {
    template: '<button class="stub-btn" @click="$emit(\'click\', $event)"><slot /></button>',
  },
};

describe('KindOfFabricPage.vue', () => {
  it('rendert die Liste und einen Add-Button', () => {
    const wrapper = mount(KindOfFabricPage, { global: { stubs } });
    expect(wrapper.find('.kol-stub').exists()).toBe(true);
    expect(wrapper.find('.stub-btn').exists()).toBe(true);
  });
});
