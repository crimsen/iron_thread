/**
 * Tests für die GenericInputs-Komponente.
 *
 * Prüft die korrekte Darstellung des LoadingOverlay basierend auf
 * der `loading`-Prop, sowie das grundlegende Rendering des Formulars.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import type { FieldConfigProject } from 'src/components/generic/genericType';

// Promise-ähnliches Objekt, das .catch() unterstützt (für debug/error/info)
const { createLogMock } = vi.hoisted(() => ({
  createLogMock: () => {
    const fn = vi.fn(() => ({
      catch: vi.fn(),
      then: vi.fn(),
      finally: vi.fn(),
    }));
    return fn;
  },
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: createLogMock(),
  error: createLogMock(),
  info: createLogMock(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
  convertFileSrc: vi.fn((path: string) => `mock-${path}`),
}));

// GenericMultiPhoto mocken als Stub
vi.mock('src/components/generic/GenericMultiPhoto.vue', () => ({
  default: {
    name: 'GenericMultiPhoto',
    template: '<div class="stub-multi-photo" />',
    props: ['modelValue'],
  },
}));

// LoadingOverlay mocken, damit wir sein Erscheinen prüfen können
vi.mock('src/components/generic/LoadingOverlay.vue', () => ({
  default: {
    name: 'LoadingOverlay',
    template: '<div class="stub-loading-overlay" v-if="loading" />',
    props: ['loading', 'label'],
  },
}));

describe('GenericInputs.vue', () => {
  /** Ein einfaches Schema für Projekte */
  const projectSchema: FieldConfigProject[] = [
    { key: 'name', label: 'Name', type: 'text' },
    { key: 'size', label: 'Size', type: 'number' },
  ];

  /** Globale Stubs für Quasar-Komponenten */
  const globalStubs = {
    stubs: {
      'q-card': { template: '<div class="stub-card"><slot /></div>' },
      'q-toolbar': { template: '<div class="stub-toolbar"><slot /></div>' },
      'q-card-section': { template: '<div class="stub-section"><slot /></div>' },
      'q-card-actions': { template: '<div class="stub-actions"><slot /></div>' },
      'q-btn': {
        template: '<button class="stub-btn" @click="$listeners?.click || (() => {})"><slot /></button>',
      },
      'q-input': {
        template: '<div class="stub-input"><span class="stub-model">{{ modelValue }}</span></div>',
        props: ['modelValue', 'label', 'type', 'readonly'],
      },
      'q-chip': { template: '<span class="stub-chip"><slot /></span>', props: ['color', 'text-color'] },
    },
    directives: {
      ripple: { mounted: vi.fn() },
      'close-popup': { mounted: vi.fn() },
    },
  };

  it('rendert das Formular mit dem übergebenen Schema', () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue: { name: 'Test', size: 10 },
        schema: projectSchema,
      },
      global: globalStubs,
    });

    expect(wrapper.find('.stub-input').exists()).toBe(true);
    expect(wrapper.text()).toContain('Test');
  });

  it('zeigt KEIN LoadingOverlay wenn loading=false (Standard)', () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue: { name: 'Test', size: 10 },
        schema: projectSchema,
        loading: false,
      },
      global: globalStubs,
    });

    const overlay = wrapper.findComponent({ name: 'LoadingOverlay' });
    expect(overlay.exists()).toBe(true);
    expect(overlay.props('loading')).toBe(false);
  });

  it('zeigt LoadingOverlay wenn loading=true', () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue: { name: 'Test', size: 10 },
        schema: projectSchema,
        loading: true,
      },
      global: globalStubs,
    });

    const overlay = wrapper.findComponent({ name: 'LoadingOverlay' });
    expect(overlay.exists()).toBe(true);
    expect(overlay.props('loading')).toBe(true);
    expect(overlay.props('label')).toBe('Speichern…');
  });

  it('ändert den Ladezustand wenn sich loading-Prop ändert', async () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue: { name: 'Test', size: 10 },
        schema: projectSchema,
        loading: false,
      },
      global: globalStubs,
    });

    let overlay = wrapper.findComponent({ name: 'LoadingOverlay' });
    expect(overlay.props('loading')).toBe(false);

    await wrapper.setProps({ loading: true });
    overlay = wrapper.findComponent({ name: 'LoadingOverlay' });
    expect(overlay.props('loading')).toBe(true);
  });

  it('emittiert "save" mit den richtigen Daten', async () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue: { name: 'Test', size: 10 },
        schema: projectSchema,
      },
      global: globalStubs,
    });

    // Den Save-Button-Text im Slots-Inhalt finden
    // In globalStubs: q-btn rendert <button class="stub-btn"><slot /></button>
    // Der Save-Button enthält den Text "Save" im Slot
    const allButtons = wrapper.findAll('.stub-btn');
    // Cancel = 0, Save = 1 (ohne deletable)
    expect(allButtons.length).toBe(2);
    
    // Den native click event auf dem zweiten Button auslösen
    // Direkter Weg: die saveModelValue-Funktion über die Komponente aufrufen
    await allButtons[1]!.trigger('click');
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted('save')).toBeTruthy();
    expect(wrapper.emitted('save')?.[0]?.[0]).toEqual({ name: 'Test', size: 10 });
  });

  it('emittiert "cancel" beim Klick auf Cancel', async () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue: { name: 'Test', size: 10 },
        schema: projectSchema,
      },
      global: globalStubs,
    });

    const allButtons = wrapper.findAll('.stub-btn');
    await allButtons[0]!.trigger('click');
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted('cancel')).toBeTruthy();
  });
});
