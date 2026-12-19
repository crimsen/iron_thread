/**
 * Tests für die PdfPreview-Komponente.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import PdfPreview from 'src/components/patterns/PdfPreview.vue';

vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((p: string) => `asset://${p}`),
}));

const stubs = {
  'q-dialog': { template: '<div class="stub-dialog"><slot /></div>', props: ['modelValue'] },
  'q-card': { template: '<div class="stub-card"><slot /></div>' },
  'q-card-section': { template: '<div class="stub-section"><slot /></div>' },
  'q-toolbar': { template: '<div class="stub-toolbar"><slot /></div>' },
  'q-toolbar-title': { template: '<div class="stub-title"><slot /></div>' },
  'q-btn': {
    template: '<button class="stub-btn" @click="$emit(\'click\', $event)"><slot /></button>',
  },
  'q-spinner': { template: '<span class="stub-spinner" />' },
  'q-icon': { template: '<span class="stub-icon" />' },
};

describe('PdfPreview.vue', () => {
  it('zeigt den Dateinamen und ein embed-Element', () => {
    const wrapper = mount(PdfPreview, {
      props: { modelValue: true, filePath: '/data/pattern/kleid.pdf' },
      global: { stubs },
    });
    expect(wrapper.text()).toContain('kleid.pdf');
    const embed = wrapper.find('embed');
    expect(embed.exists()).toBe(true);
    expect(embed.attributes('src')).toBe('asset:///data/pattern/kleid.pdf');
  });

  it('zeigt "Kein PDF ausgewählt" ohne Pfad', () => {
    const wrapper = mount(PdfPreview, {
      props: { modelValue: true, filePath: null },
      global: { stubs },
    });
    expect(wrapper.text()).toContain('Kein PDF ausgewählt');
    expect(wrapper.find('embed').exists()).toBe(false);
  });

  it('emittiert update:modelValue=false beim Schließen', async () => {
    const wrapper = mount(PdfPreview, {
      props: { modelValue: true, filePath: '/a.pdf' },
      global: { stubs },
    });
    await wrapper.find('.stub-btn').trigger('click');
    expect(wrapper.emitted('update:modelValue')).toContainEqual([false]);
  });
});
