/**
 * Tests für die PatternPage.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import PatternPage from 'src/pages/PatternPage.vue';

vi.mock('src/components/patterns/PatternsList.vue', () => ({
  default: { name: 'PatternsList', template: '<div class="pl-stub" />' },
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

describe('PatternPage.vue', () => {
  beforeEach(() => setActivePinia(createPinia()));

  it('rendert die Liste und den Hinzufügen-Dialog', () => {
    const wrapper = mount(PatternPage, { global: { stubs } });
    expect(wrapper.find('.pl-stub').exists()).toBe(true);
    expect(wrapper.find('.gi-stub').text()).toContain('Neues Schnittmuster');
  });

  it('öffnet den Dialog beim Klick auf den FAB', async () => {
    const wrapper = mount(PatternPage, { global: { stubs } });
    expect(wrapper.find('.stub-dialog').attributes('data-open')).toBe('false');
    await wrapper.find('.stub-btn').trigger('click');
    expect(wrapper.find('.stub-dialog').attributes('data-open')).toBe('true');
  });
});
