/**
 * Tests für die GenericFile-Komponente (Multi-PDF-Manager für Schnittmuster).
 *
 * Prüft: neu hinzugefügte PDFs landen in `newFilePaths` (Emit), der Stern setzt
 * `mainFilePath` (Emit), und das Löschen einer Zeile entfernt den Pfad aus der
 * Keep-List bzw. den neuen Pfaden.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import GenericFile from 'src/components/generic/GenericFile.vue';

// Utils: Datei/Thumbnail-Handling und Öffnen mocken.
vi.mock('src/utils', () => ({
  savePdfToDisk: vi.fn((file: File) => Promise.resolve(`/data/pattern/${file.name}`)),
  generatePdfThumbnail: vi.fn(() => Promise.resolve('/data/pattern/x.thumb.png')),
  pdfThumbnailPath: vi.fn((p: string | null) =>
    p && /\.pdf$/i.test(p) ? p.replace(/\.pdf$/i, '.thumb.png') : null,
  ),
  shareFile: vi.fn(() => Promise.resolve()),
}));

vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((p: string) => `asset://${p}`),
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

/** Quasar-Stubs: q-btn emittiert NICHT selbst `click` (Fallthrough-Listener feuert). */
const stubs = {
  'q-list': { template: '<div class="stub-list"><slot /></div>' },
  'q-item': { template: '<div class="stub-item"><slot /></div>' },
  'q-item-section': { template: '<div class="stub-item-section"><slot /></div>' },
  'q-item-label': { template: '<div class="stub-item-label"><slot /></div>' },
  'q-avatar': { template: '<div class="stub-avatar"><slot /></div>' },
  'q-img': { template: '<img class="stub-img" :src="src" />', props: ['src'] },
  'q-icon': { template: '<span class="stub-icon" />' },
  'q-btn': {
    template: '<button class="stub-btn" :data-icon="icon"><slot /></button>',
    props: ['icon', 'label'],
  },
  'q-tooltip': { template: '<span class="stub-tooltip"><slot /></span>' },
  'q-spinner-dots': { template: '<span class="stub-spinner" />' },
  qFile: {
    name: 'QFile',
    template: '<div class="stub-file"></div>',
    props: ['accept', 'multiple'],
  },
};

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe('GenericFile.vue', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('zeigt einen Leerzustand, wenn keine PDFs vorhanden sind', () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: [] },
      global: { stubs },
    });
    expect(wrapper.text()).toContain('Noch kein PDF hinzugefügt');
  });

  it('rendert eine Zeile pro vorhandenem PDF', () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/a.pdf', '/b.pdf'] },
      global: { stubs },
    });
    expect(wrapper.findAll('.stub-item')).toHaveLength(2);
    expect(wrapper.text()).toContain('a.pdf');
    expect(wrapper.text()).toContain('b.pdf');
  });

  it('schreibt zwei ausgewählte PDFs und emittiert ihre Pfade als newFilePaths', async () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: [] },
      global: { stubs },
    });

    const fileA = new File(['a'], 'a.pdf', { type: 'application/pdf' });
    const fileB = new File(['b'], 'b.pdf', { type: 'application/pdf' });
    await wrapper.findComponent({ name: 'QFile' }).vm.$emit('update:modelValue', [fileA, fileB]);
    await flush();
    await wrapper.vm.$nextTick();

    const paths = wrapper.emitted('update:paths');
    expect(paths?.at(-1)).toEqual([['/data/pattern/a.pdf', '/data/pattern/b.pdf']]);
    expect(wrapper.findAll('.stub-item')).toHaveLength(2);
  });

  it('setzt das Haupt-PDF per Stern-Tap (update:main)', async () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/a.pdf', '/b.pdf'] },
      global: { stubs },
    });
    await wrapper.vm.$nextTick();

    const mains = wrapper.emitted('update:main');
    // Standard: erstes PDF ist Haupt-PDF.
    expect(mains?.at(-1)).toEqual(['/a.pdf']);

    // Zweiten Stern-Button finden und klicken.
    const starButtons = wrapper.findAll('.stub-btn[data-icon="star_border"]');
    await starButtons[0]!.trigger('click');

    expect(wrapper.emitted('update:main')?.at(-1)).toEqual(['/b.pdf']);
  });

  it('entfernt beim Löschen einer Zeile den Pfad aus der Keep-List', async () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/a.pdf', '/b.pdf'] },
      global: { stubs },
    });
    await wrapper.vm.$nextTick();

    const deleteButtons = wrapper.findAll('.stub-btn[data-icon="delete"]');
    await deleteButtons[0]!.trigger('click');

    expect(wrapper.emitted('update:modelValue')?.at(-1)).toEqual([['/b.pdf']]);
  });

  it('fällt auf das neue erste PDF zurück, wenn das Haupt-PDF gelöscht wird', async () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/a.pdf', '/b.pdf'] },
      global: { stubs },
    });
    await wrapper.vm.$nextTick();

    // Haupt-PDF auf /b.pdf setzen.
    const starButtons = wrapper.findAll('.stub-btn[data-icon="star_border"]');
    await starButtons[0]!.trigger('click');
    expect(wrapper.emitted('update:main')?.at(-1)).toEqual(['/b.pdf']);

    // /b.pdf löschen -> Haupt-PDF muss auf /a.pdf zurückfallen.
    const deleteButtons = wrapper.findAll('.stub-btn[data-icon="delete"]');
    await deleteButtons[1]!.trigger('click');

    expect(wrapper.emitted('update:main')?.at(-1)).toEqual(['/a.pdf']);
  });

  it('blendet im readonly-Modus alle Änderungs-Controls aus', () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/a.pdf'], readonly: true },
      global: { stubs },
    });
    expect(wrapper.find('.stub-btn[data-icon="delete"]').exists()).toBe(false);
    expect(wrapper.find('.stub-btn[data-icon="star_border"]').exists()).toBe(false);
    expect(wrapper.find('.stub-btn[data-icon="star"]').exists()).toBe(false);
  });
});
