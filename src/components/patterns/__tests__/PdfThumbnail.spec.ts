/**
 * Tests für die PdfThumbnail-Komponente.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { defineComponent } from 'vue';
import PdfThumbnail from 'src/components/patterns/PdfThumbnail.vue';

vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((p: string) => `asset://${p}`),
}));

const stubs = {
  'q-img': { template: '<img class="stub-img" :src="src" />', props: ['src'] },
  'q-icon': { template: '<span class="stub-icon" />' },
};

describe('PdfThumbnail.vue', () => {
  it('zeigt ohne Pfad nur das Icon-Fallback', () => {
    const wrapper = mount(PdfThumbnail, { props: { filePath: null }, global: { stubs } });
    expect(wrapper.find('.stub-img').exists()).toBe(false);
    expect(wrapper.find('.stub-icon').exists()).toBe(true);
  });

  it('lädt das generierte Thumbnail-PNG mit konvertierter URL', () => {
    const wrapper = mount(PdfThumbnail, {
      props: { filePath: '/data/pattern/a.pdf' },
      global: { stubs },
    });
    const img = wrapper.find('.stub-img');
    expect(img.exists()).toBe(true);
    expect(img.attributes('src')).toBe('asset:///data/pattern/a.thumb.png');
  });

  it('zeigt den Zähler-Badge bei mehreren Dateien', () => {
    const wrapper = mount(PdfThumbnail, {
      props: { filePath: '/a.pdf', fileCount: 3 },
      global: { stubs },
    });
    expect(wrapper.text()).toContain('+2');
  });

  it('emittiert preview mit dem Pfad beim Klick', async () => {
    const wrapper = mount(PdfThumbnail, {
      props: { filePath: '/a.pdf' },
      global: { stubs },
    });
    await wrapper.find('.pdf-thumbnail').trigger('click');
    expect(wrapper.emitted('preview')).toEqual([['/a.pdf']]);
  });

  // Regression #25: der Klick darf nicht zur Karte durchlaufen (die öffnet sonst
  // zusätzlich den Schnittmuster-Dialog).
  it('stoppt das Klick-Bubbling zum übergeordneten Handler', async () => {
    const parentClick = vi.fn();
    const Host = defineComponent({
      components: { PdfThumbnail },
      template: '<div class="host" @click="parentClick"><PdfThumbnail file-path="/a.pdf" /></div>',
      setup: () => ({ parentClick }),
    });
    const wrapper = mount(Host, { global: { stubs } });

    await wrapper.find('.pdf-thumbnail').trigger('click');

    expect(parentClick).not.toHaveBeenCalled();
    expect(wrapper.findComponent(PdfThumbnail).emitted('preview')).toEqual([['/a.pdf']]);
  });
});
