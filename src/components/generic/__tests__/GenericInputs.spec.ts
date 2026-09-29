/**
 * Tests für die GenericInputs-Komponente.
 *
<<<<<<< HEAD
 * Prüft die korrekte Darstellung des LoadingOverlay basierend auf
 * der `loading`-Prop, sowie das grundlegende Rendering des Formulars.
=======
 * Prüft die Darstellung des LoadingOverlay basierend auf der loading-Prop
 * und die korrekte Deaktivierung des Save-Buttons während des Ladens.
>>>>>>> f5972ca (feat: add loading animations for pattern operations)
 *
 * @vitest-environment happy-dom
 */

<<<<<<< HEAD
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
=======
import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import type { FieldConfigPattern } from 'src/components/generic/genericType';

// LoadingOverlay als Stub
vi.mock('src/components/generic/LoadingOverlay.vue', () => ({
  default: {
    name: 'LoadingOverlay',
    props: ['loading', 'label', 'absolute'],
    template: '<div v-if=\"loading\" class=\"loading-overlay-stub\">{{ label }}</div>',
>>>>>>> f5972ca (feat: add loading animations for pattern operations)
  },
}));

vi.mock('@tauri-apps/plugin-log', () => ({
<<<<<<< HEAD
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
=======
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

// GenericFile, GenericPhoto, GenericMultiPhoto als Stubs
vi.mock('src/components/generic/GenericFile.vue', () => ({
  default: {
    name: 'GenericFile',
    template: '<div class=\"generic-file-stub\"></div>',
  },
}));

vi.mock('src/components/generic/GenericPhoto.vue', () => ({
  default: {
    name: 'GenericPhoto',
    template: '<div class=\"generic-photo-stub\"></div>',
  },
}));

vi.mock('src/components/generic/GenericMultiPhoto.vue', () => ({
  default: {
    name: 'GenericMultiPhoto',
    template: '<div class=\"generic-multiphoto-stub\"></div>',
  },
}));

// FabricSelect, KindOfFabricSelect, PatternSelect als Stubs
vi.mock('src/components/fabrics/FabricSelect.vue', () => ({
  default: {
    name: 'FabricSelect',
    template: '<div class=\"fabric-select-stub\"></div>',
  },
}));

vi.mock('src/components/kindOfFabric/KindOfFabricSelect.vue', () => ({
  default: {
    name: 'KindOfFabricSelect',
    template: '<div class=\"kind-of-fabric-select-stub\"></div>',
  },
}));

vi.mock('src/components/patterns/PatternSelect.vue', () => ({
  default: {
    name: 'PatternSelect',
    template: '<div class=\"pattern-select-stub\"></div>',
>>>>>>> f5972ca (feat: add loading animations for pattern operations)
  },
}));

describe('GenericInputs.vue', () => {
<<<<<<< HEAD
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
=======
  const globalStubs = {
    stubs: {
      'q-card': { template: '<div class=\"stub-card\"><slot /></div>' },
      'q-card-section': { template: '<div class=\"stub-section\"><slot /></div>' },
      'q-card-actions': { template: '<div class=\"stub-actions\"><slot /></div>' },
      'q-toolbar': { template: '<div class=\"stub-toolbar\"><slot /></div>' },
      'q-input': {
        template: '<div class="stub-input">{{ label }}: {{ modelValue }}</div>',
        props: ['modelValue', 'label', 'readonly'],
      },
      'q-btn': {
        template: '<button class="stub-btn" :disabled="disable">{{ label }}<slot /></button>',
        props: ['disable', 'label'],
      },
      'q-chip': { template: '<span class="stub-chip"><slot /></span>' },
    },
  };

  const simpleSchema: FieldConfigPattern[] = [
    { key: 'name', label: 'Name', type: 'text' },
  ];

  const modelValue = { id: -1, name: 'Test', designer: null, price: null, projects: [], filePath: null, filePaths: [] };

  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('zeigt kein LoadingOverlay, wenn loading false ist', () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue,
        schema: simpleSchema,
>>>>>>> f5972ca (feat: add loading animations for pattern operations)
        loading: false,
      },
      global: globalStubs,
    });

<<<<<<< HEAD
    const overlay = wrapper.findComponent({ name: 'LoadingOverlay' });
    expect(overlay.exists()).toBe(true);
    expect(overlay.props('loading')).toBe(false);
  });

  it('zeigt LoadingOverlay wenn loading=true', () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue: { name: 'Test', size: 10 },
        schema: projectSchema,
=======
    expect(wrapper.find('.loading-overlay-stub').exists()).toBe(false);
  });

  it('zeigt LoadingOverlay, wenn loading true ist', () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue,
        schema: simpleSchema,
>>>>>>> f5972ca (feat: add loading animations for pattern operations)
        loading: true,
      },
      global: globalStubs,
    });

<<<<<<< HEAD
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
=======
    expect(wrapper.find('.loading-overlay-stub').exists()).toBe(true);
  });

  it('zeigt den Standard-Label-Text, wenn kein loadingLabel gesetzt ist', () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue,
        schema: simpleSchema,
        loading: true,
      },
      global: globalStubs,
    });

    expect(wrapper.text()).toContain('Saving...');
  });

  it('zeigt den benutzerdefinierten Label-Text, wenn loadingLabel gesetzt ist', () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue,
        schema: simpleSchema,
        loading: true,
        loadingLabel: 'Custom Loading Label',
      },
      global: globalStubs,
    });

    expect(wrapper.text()).toContain('Custom Loading Label');
  });

  it('deaktiviert den Save-Button, wenn loading true ist', () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue,
        schema: simpleSchema,
        loading: true,
      },
      global: globalStubs,
    });

    // Der Save-Button sollte disabled sein — das Attribut wird über
    // `:disabled="loading"` auf das native button-Element übertragen
    const saveButton = wrapper.find('button.stub-btn[disabled]');
    expect(saveButton.exists()).toBe(true);
    expect(saveButton.text()).toBe('Save');
  });

  it('aktiviert den Save-Button, wenn loading false ist', () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue,
        schema: simpleSchema,
>>>>>>> f5972ca (feat: add loading animations for pattern operations)
        loading: false,
      },
      global: globalStubs,
    });

<<<<<<< HEAD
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
=======
    // Der Save-Button sollte kein disabled-Attribut haben
    const buttons = wrapper.findAll('button.stub-btn');
    const saveButton = buttons.filter((b) => b.text() === 'Save')[0];
    expect(saveButton).toBeDefined();
    expect(saveButton.attributes('disabled')).toBeUndefined();
  });

  it('reagiert auf dynamische Änderungen der loading-Prop', async () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue,
        schema: simpleSchema,
        loading: false,
      },
      global: globalStubs,
    });

    // Anfangs kein Overlay
    expect(wrapper.find('.loading-overlay-stub').exists()).toBe(false);

    // loading auf true setzen
    await wrapper.setProps({ loading: true });

    // Overlay sollte jetzt sichtbar sein
    expect(wrapper.find('.loading-overlay-stub').exists()).toBe(true);

    // loading wieder auf false setzen
    await wrapper.setProps({ loading: false });

    // Overlay sollte verschwunden sein
    expect(wrapper.find('.loading-overlay-stub').exists()).toBe(false);
  });
});
>>>>>>> f5972ca (feat: add loading animations for pattern operations)
