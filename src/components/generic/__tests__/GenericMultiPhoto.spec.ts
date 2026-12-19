/**
 * Tests für die GenericMultiPhoto-Komponente (Foto-Galerie).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import GenericMultiPhoto from 'src/components/generic/GenericMultiPhoto.vue';

vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((p: string) => `asset://${p}`),
}));

const stubs = {
  'q-img': { template: '<img class="stub-img" />', props: ['src'] },
  'q-btn': {
    template: '<button class="stub-btn"><slot /></button>',
  },
  'q-file': { template: '<input type="file" />' },
};

describe('GenericMultiPhoto.vue', () => {
  beforeEach(() => vi.clearAllMocks());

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
});
