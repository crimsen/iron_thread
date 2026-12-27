/**
 * Tests für die GenericMultiPhoto-Komponente (Foto-Galerie).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import GenericMultiPhoto from 'src/components/generic/GenericMultiPhoto.vue';

const { desktop, invoke, notify, openPath, shareFile } = vi.hoisted(() => ({
  desktop: vi.fn(() => false),
  invoke: vi.fn(),
  notify: vi.fn(),
  openPath: vi.fn(),
  shareFile: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((p: string) => `asset://${p}`),
  invoke,
}));
vi.mock('@tauri-apps/plugin-opener', () => ({ openPath }));
vi.mock('src/utils/nativeDesktop', () => ({ isNativeDesktop: desktop }));
vi.mock('src/utils', () => ({
  pickImageToDisk: vi.fn(),
  shareFile,
  takePhotoToDisk: vi.fn(),
}));
vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  Notify: { create: notify },
}));

const stubs = {
  'q-img': { template: '<img class="stub-img" :src="src" />', props: ['src'] },
  'q-btn': {
    template: '<button class="stub-btn" v-bind="$attrs"><slot /></button>',
    inheritAttrs: false,
  },
  'q-file': { template: '<input type="file" />' },
};

describe('GenericMultiPhoto.vue', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    desktop.mockReturnValue(false);
    invoke.mockResolvedValue('/saved/copy.jpg');
  });

  it('zeigt einen Platzhalter ohne Fotos', () => {
    const wrapper = mount(GenericMultiPhoto, {
      props: { modelValue: [] },
      global: { stubs },
    });
    expect(wrapper.text()).toContain('Keine Fotos vorhanden');
  });

  it('rendert für jeden Pfad ein Bild', () => {
    const wrapper = mount(GenericMultiPhoto, {
      props: { modelValue: ['/a.png', '/b.png'] },
      global: { stubs },
    });
    expect(wrapper.findAll('.stub-img')).toHaveLength(2);
  });

  it('blendet Buttons im readonly-Modus aus', () => {
    const wrapper = mount(GenericMultiPhoto, {
      props: { modelValue: ['/a.png'], readonly: true },
      global: { stubs },
    });
    expect(wrapper.find('.glass-bg-negative').exists()).toBe(false);
    expect(wrapper.text()).not.toContain('Foto aufnehmen');
  });

  it('entfernt ein bestehendes Foto und emittiert das aktualisierte Array', async () => {
    const wrapper = mount(GenericMultiPhoto, {
      props: { modelValue: ['/a.png', '/b.png'] },
      global: { stubs },
    });
    await wrapper.find('.glass-bg-negative').trigger('click');

    const emitted = wrapper.emitted('update:modelValue');
    expect(emitted).toBeTruthy();
    expect(emitted![0]).toEqual([['/b.png']]);
  });

  it('emittiert beim Klick auf ein Foto den Index', async () => {
    const wrapper = mount(GenericMultiPhoto, {
      props: { modelValue: ['/a.png', '/b.png'] },
      global: { stubs },
    });
    await wrapper.findAll('.stub-img')[1]!.trigger('click');
    expect(wrapper.emitted('select')).toEqual([[1]]);
  });

  it('zeigt auf Desktop den Preview-Pfad, öffnet und kopiert aber nur das Original', async () => {
    desktop.mockReturnValue(true);
    const wrapper = mount(GenericMultiPhoto, {
      props: {
        modelValue: ['/app/project/original.jpg'],
        previewPaths: ['/app/project/preview.jpg'],
      },
      global: { stubs },
    });

    expect(wrapper.find('.stub-img').attributes('src')).toBe('asset:///app/project/preview.jpg');
    await wrapper.find('.stub-btn[aria-label="Öffnen"]').trigger('click');
    await wrapper.find('.stub-btn[aria-label="Kopie speichern …"]').trigger('click');

    expect(openPath).toHaveBeenCalledWith('/app/project/original.jpg');
    expect(invoke).toHaveBeenCalledWith('save_media_copy', {
      source: '/app/project/original.jpg',
      suggestedName: 'original.jpg',
    });
  });

  it('behält mobil das Teilen des Originals bei', async () => {
    const wrapper = mount(GenericMultiPhoto, {
      props: {
        modelValue: ['/app/project/original.jpg'],
        previewPaths: ['/app/project/preview.jpg'],
        readonly: true,
      },
      global: { stubs },
    });

    await wrapper.find('.stub-btn').trigger('click');

    expect(shareFile).toHaveBeenCalledWith('/app/project/original.jpg');
    expect(wrapper.find('.stub-btn[aria-label="Kopie speichern …"]').exists()).toBe(false);
  });

  it('bietet für neu aufgenommene Fotos keine Desktop-Kopie-Aktion an', async () => {
    desktop.mockReturnValue(true);
    const wrapper = mount(GenericMultiPhoto, {
      props: { modelValue: [] },
      global: { stubs },
    });
    (wrapper.vm as any).capturedPaths = ['/app/cache/new.jpg'];
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-btn[aria-label="Kopie speichern …"]').exists()).toBe(false);
  });
});
