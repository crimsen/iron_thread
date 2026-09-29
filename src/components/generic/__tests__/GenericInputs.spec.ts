/**
 * Tests für die GenericInputs-Komponente.
 *
 * Prüft die korrekte Darstellung des LoadingOverlay basierend auf
 * der `loading`-Prop (inkl. Label-Text und Button-Deaktivierung),
 * sowie das grundlegende Rendering und die Event-Emission.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import type { FieldConfigProject, FieldConfigPattern } from 'src/components/generic/genericType';

// Promise-aehnliches Objekt, das .catch() unterstuetzt (fuer debug/error/info)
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

// LoadingOverlay als Stub
vi.mock('src/components/generic/LoadingOverlay.vue', () => ({
  default: {
    name: 'LoadingOverlay',
    props: ['loading', 'label', 'absolute'],
    template: '<div class="stub-loading-overlay" v-if="loading">{{ label }}</div>',
  },
}));

// Generic-Input-Stubs
vi.mock('src/components/generic/GenericFile.vue', () => ({
  default: { name: 'GenericFile', template: '<div class="stub-generic-file"></div>' },
}));
vi.mock('src/components/generic/GenericPhoto.vue', () => ({
  default: { name: 'GenericPhoto', template: '<div class="stub-generic-photo"></div>' },
}));
vi.mock('src/components/generic/GenericMultiPhoto.vue', () => ({
  default: { name: 'GenericMultiPhoto', template: '<div class="stub-multi-photo" />', props: ['modelValue'] },
}));
vi.mock('src/components/fabrics/FabricSelect.vue', () => ({
  default: { name: 'FabricSelect', template: '<div class="stub-fabric-select"></div>' },
}));
vi.mock('src/components/kindOfFabric/KindOfFabricSelect.vue', () => ({
  default: { name: 'KindOfFabricSelect', template: '<div class="stub-kind-select"></div>' },
}));
vi.mock('src/components/patterns/PatternSelect.vue', () => ({
  default: { name: 'PatternSelect', template: '<div class="stub-pattern-select"></div>' },
}));

describe('GenericInputs.vue', () => {
  const globalStubs = {
    stubs: {
      'q-card': { template: '<div class="stub-card"><slot /></div>' },
      'q-toolbar': { template: '<div class="stub-toolbar"><slot /></div>' },
      'q-card-section': { template: '<div class="stub-section"><slot /></div>' },
      'q-card-actions': { template: '<div class="stub-actions"><slot /></div>' },
      'q-input': {
        template: '<div class="stub-input"><span class="stub-model">{{ modelValue }}</span></div>',
        props: ['modelValue', 'label', 'type', 'readonly'],
      },
      'q-btn': {
        template: '<button class="stub-btn" :disabled="disable">{{ label }}<slot /></button>',
        props: ['disable', 'label'],
      },
      'q-chip': { template: '<span class="stub-chip"><slot /></span>', props: ['color', 'text-color'] },
    },
    directives: {
      ripple: { mounted: vi.fn() },
      'close-popup': { mounted: vi.fn() },
    },
  };

  const projectSchema: FieldConfigProject[] = [
    { key: 'name', label: 'Name', type: 'text' },
    { key: 'size', label: 'Size', type: 'number' },
  ];

  const patternSchema: FieldConfigPattern[] = [
    { key: 'name', label: 'Name', type: 'text' },
  ];

  const patternModelValue = {
    id: -1, name: 'Test', designer: null, price: null,
    projects: [], filePath: null, filePaths: [],
  };

  beforeEach(() => {
    vi.clearAllMocks();
  });

  // Rendering
  it('rendert das Formular mit dem uebergebenen Schema', () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: { name: 'Test', size: 10 }, schema: projectSchema },
      global: globalStubs,
    });
    expect(wrapper.find('.stub-input').exists()).toBe(true);
    expect(wrapper.text()).toContain('Test');
  });

  // LoadingOverlay Sichtbarkeit
  it('zeigt KEIN LoadingOverlay wenn loading=false', () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: { name: 'Test', size: 10 }, schema: projectSchema, loading: false },
      global: globalStubs,
    });
    expect(wrapper.find('.stub-loading-overlay').exists()).toBe(false);
  });

  it('zeigt LoadingOverlay wenn loading=true', () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: { name: 'Test', size: 10 }, schema: projectSchema, loading: true },
      global: globalStubs,
    });
    expect(wrapper.find('.stub-loading-overlay').exists()).toBe(true);
  });

  // Label-Text
  it('zeigt Standard-Label "Saving..." wenn kein loadingLabel', () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: patternModelValue, schema: patternSchema, loading: true },
      global: globalStubs,
    });
    expect(wrapper.find('.stub-loading-overlay').text()).toContain('Saving...');
  });

  it('zeigt custom-Label wenn loadingLabel gesetzt ist', () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue: patternModelValue, schema: patternSchema,
        loading: true, loadingLabel: 'Custom Label',
      },
      global: globalStubs,
    });
    expect(wrapper.find('.stub-loading-overlay').text()).toContain('Custom Label');
  });

  // Button-Zustaende
  it('deaktiviert Save-Button wenn loading=true', () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: patternModelValue, schema: patternSchema, loading: true },
      global: globalStubs,
    });
    const btn = wrapper.find('button.stub-btn[disabled]');
    expect(btn.exists()).toBe(true);
    expect(btn.text()).toBe('Save');
  });

  it('aktiviert Save-Button wenn loading=false', () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: patternModelValue, schema: patternSchema, loading: false },
      global: globalStubs,
    });
    const btns = wrapper.findAll('button.stub-btn');
    // Non-null-Assertion: der Filter liefert den Save-Button garantiert
    const save = btns.filter((b) => b.text() === 'Save')[0]!;
    expect(save).toBeDefined();
    expect(save.attributes('disabled')).toBeUndefined();
  });

  // Dynamische Aenderungen
  it('reagiert auf dynamische loading-Aenderungen', async () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: patternModelValue, schema: patternSchema, loading: false },
      global: globalStubs,
    });
    expect(wrapper.find('.stub-loading-overlay').exists()).toBe(false);

    await wrapper.setProps({ loading: true });
    expect(wrapper.find('.stub-loading-overlay').exists()).toBe(true);

    await wrapper.setProps({ loading: false });
    expect(wrapper.find('.stub-loading-overlay').exists()).toBe(false);
  });

  // Events
  it('emittiert "save" mit den richtigen Daten', async () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: { name: 'Test', size: 10 }, schema: projectSchema },
      global: globalStubs,
    });
    const btns = wrapper.findAll('.stub-btn');
    expect(btns.length).toBe(2);
    await btns[1]!.trigger('click');
    await wrapper.vm.$nextTick();
    expect(wrapper.emitted('save')).toBeTruthy();
    expect(wrapper.emitted('save')?.[0]?.[0]).toEqual({ name: 'Test', size: 10 });
  });

  it('emittiert "cancel" beim Klick auf Cancel', async () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: { name: 'Test', size: 10 }, schema: projectSchema },
      global: globalStubs,
    });
    const btns = wrapper.findAll('.stub-btn');
    await btns[0]!.trigger('click');
    await wrapper.vm.$nextTick();
    expect(wrapper.emitted('cancel')).toBeTruthy();
  });
});
