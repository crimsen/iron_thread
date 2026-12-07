/**
 * Tests für die ErrorNotFound-Seite (404).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import ErrorNotFound from 'src/pages/ErrorNotFound.vue';

const stubs = {
  'q-btn': {
    template: '<button class="stub-btn" :to="to"><slot /></button>',
    props: ['to', 'label'],
  },
};

describe('ErrorNotFound.vue', () => {
  it('zeigt den 404-Text an', () => {
    const wrapper = mount(ErrorNotFound, { global: { stubs } });
    expect(wrapper.text()).toContain('404');
    expect(wrapper.text()).toContain('Hoppla, hier gibt es nichts zu sehen.');
  });

  it('bietet einen Rücklink zur Startseite', () => {
    const wrapper = mount(ErrorNotFound, { global: { stubs } });
    expect(wrapper.find('.stub-btn').attributes('to')).toBe('/');
  });
});
