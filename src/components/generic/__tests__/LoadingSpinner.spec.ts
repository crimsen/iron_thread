/**
 * Tests für die LoadingSpinner-Komponente.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import LoadingSpinner from 'src/components/generic/LoadingSpinner.vue';

describe('LoadingSpinner.vue', () => {
  it('rendert einen Status-Container', () => {
    const wrapper = mount(LoadingSpinner);
    expect(wrapper.find('[role="status"]').exists()).toBe(true);
    expect(wrapper.find('.spinner-ring').exists()).toBe(true);
  });

  it('setzt die Größen-Klasse', () => {
    const wrapper = mount(LoadingSpinner, { props: { size: 'sm' } });
    expect(wrapper.find('[role="status"]').classes()).toContain('spinner--sm');
  });

  it('nutzt text-<color> für Quasar-Farben', () => {
    const wrapper = mount(LoadingSpinner, { props: { color: 'primary' } });
    expect(wrapper.find('[role="status"]').classes()).toContain('text-primary');
  });

  it('rendert kein Farb-Label für benutzerdefinierte Farben', () => {
    const wrapper = mount(LoadingSpinner, { props: { color: '#ff0000' } });
    expect(
      wrapper
        .find('[role="status"]')
        .classes()
        .some((c) => c.startsWith('text-')),
    ).toBe(false);
  });

  it('zeigt das (Screenreader-)Label nur wenn gesetzt', () => {
    expect(mount(LoadingSpinner).text()).toBe('');
    expect(mount(LoadingSpinner, { props: { label: 'Lädt' } }).text()).toContain('Lädt');
  });
});
