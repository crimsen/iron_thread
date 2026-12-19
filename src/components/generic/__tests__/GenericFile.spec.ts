/**
 * Tests für die GenericFile-Komponente (PDF-Upload).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import GenericFile from 'src/components/generic/GenericFile.vue';

const stubs = {
  'q-icon': { template: '<span class="stub-icon" />' },
  'q-btn': {
    template: '<button class="stub-btn"><slot /></button>',
  },
  'q-file': { template: '<input type="file" />' },
};

describe('GenericFile.vue', () => {
  it('zeigt bei einem String-Pfad den Dateinamen an', () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: '/data/pattern/my-pattern.pdf' },
      global: { stubs },
    });
    expect(wrapper.text()).toContain('my-pattern.pdf');
  });

  it('zeigt bei mehreren Pfaden die Anzahl an', () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/a.pdf', '/b.pdf'] },
      global: { stubs },
    });
    expect(wrapper.text()).toContain('2 PDF(s)');
  });

  it('zeigt den Auswahl-Hinweis ohne Datei', () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: null },
      global: { stubs },
    });
    expect(wrapper.text()).toContain('PDF auswählen');
  });

  it('zeigt im readonly-Modus keinen Löschen-Button', () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: '/a.pdf', readonly: true },
      global: { stubs },
    });
    expect(wrapper.find('.glass-bg-negative').exists()).toBe(false);
  });

  it('emittiert beim Löschen update:file mit undefined', async () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: '/a.pdf' },
      global: { stubs },
    });
    await wrapper.find('.glass-bg-negative').trigger('click');
    expect(wrapper.emitted('update:file')).toBeTruthy();
    expect(wrapper.emitted('update:file')![0]).toEqual([undefined]);
  });
});
