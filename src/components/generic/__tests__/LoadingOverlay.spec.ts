/**
 * Tests für die LoadingOverlay-Komponente.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';

const stubs = {
  teleport: true,
  'q-linear-progress': { template: '<div class="stub-progress" />', props: ['value'] },
};

describe('LoadingOverlay.vue', () => {
  it('wird nicht gerendert, wenn loading false ist', () => {
    const wrapper = mount(LoadingOverlay, { props: { loading: false }, global: { stubs } });
    expect(wrapper.find('.loading-overlay').exists()).toBe(false);
  });

  it('rendert overlay samt Label, wenn loading true ist', () => {
    const wrapper = mount(LoadingOverlay, {
      props: { loading: true, label: 'Bitte warten' },
      global: { stubs },
    });
    const overlay = wrapper.find('.loading-overlay');
    expect(overlay.exists()).toBe(true);
    expect(overlay.attributes('role')).toBe('alertdialog');
    expect(wrapper.text()).toContain('Bitte warten');
  });

  it('nutzt die absolute-Klasse wenn absolute=true', () => {
    const wrapper = mount(LoadingOverlay, {
      props: { loading: true, absolute: true },
      global: { stubs },
    });
    expect(wrapper.find('.loading-overlay').classes()).toContain('overlay--absolute');
  });

  it('zeigt Fortschrittsbalken und Prozentwert ab progress >= 0', () => {
    const wrapper = mount(LoadingOverlay, {
      props: { loading: true, progress: 50, showPercent: true },
      global: { stubs },
    });
    expect(wrapper.find('.stub-progress').exists()).toBe(true);
    expect(wrapper.text()).toContain('50%');
  });
});
