/**
 * Tests für die App-Wurzelkomponente (src/App.vue).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import App from 'src/App.vue';

describe('App.vue', () => {
  it('rendert den Router-View', () => {
    const wrapper = mount(App, {
      global: { stubs: { 'router-view': { template: '<div class="rv" />' } } },
    });
    expect(wrapper.find('.rv').exists()).toBe(true);
  });
});
