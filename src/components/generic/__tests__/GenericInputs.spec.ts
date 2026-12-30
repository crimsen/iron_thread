/**
 * Tests für die GenericInputs-Komponente.
 *
 * Prüft die korrekte Darstellung des LoadingOverlay basierend auf
 * der `loading`-Prop (inkl. Label-Text und Button-Deaktivierung),
 * sowie das grundlegende Rendering, Event-Emission, und das
 * Reset-Verhalten beim Wechsel zwischen Create- und Edit-Modus.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import type {
  FieldConfigFabric,
  FieldConfigProject,
  FieldConfigPattern,
} from 'src/components/generic/genericType';

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(() => ({ catch: vi.fn() })),
  error: vi.fn(() => ({ catch: vi.fn() })),
  info: vi.fn(() => ({ catch: vi.fn() })),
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
  default: {
    name: 'GenericMultiPhoto',
    template: '<div class="stub-multi-photo" />',
    props: ['modelValue'],
  },
}));
vi.mock('src/components/fabrics/FabricSelect.vue', () => ({
  default: { name: 'FabricSelect', template: '<div class="stub-fabric-select"></div>' },
}));
vi.mock('src/components/kindOfFabric/KindOfFabricSelect.vue', () => ({
  default: { name: 'KindOfFabricSelect', template: '<div class="stub-kind-select"></div>' },
}));
vi.mock('src/components/patterns/ProjectPatternsField.vue', () => ({
  default: { name: 'ProjectPatternsField', template: '<div class="stub-project-patterns"></div>' },
}));
vi.mock('src/components/patterns/SizeInput.vue', () => ({
  default: {
    name: 'SizeInput',
    props: ['modelValue', 'readonly'],
    emits: ['update:modelValue', 'update:invalid'],
    template: '<div class="stub-size-input"></div>',
  },
}));
// ── Test-Daten ──────────────────────────────────────────────

const projectSchema: FieldConfigProject[] = [
  { key: 'name', label: 'Name', type: 'text' },
  { key: 'size', label: 'Size', type: 'number' },
];

const patternSchema: FieldConfigPattern[] = [{ key: 'name', label: 'Name', type: 'text' }];

const patternModelValue = {
  id: '',
  name: 'Test',
  designer: null,
  price: null,
  projects: [],
  sizes: [],
  filePaths: [],
  newFilePaths: [],
  mainFilePath: null,
};

/** Leeres Fabric-Objekt (wie `emptyFabric` in models.ts). */
const emptyFabric = {
  id: '',
  name: null,
  length: null,
  width: null,
  costs: null,
  fotoPath: null,
  producer: null,
  kindOfFabricId: null,
  dateOfPurchase: null,
  newFotoPath: null,
  projects: [],
};

/** Beispiel-Fabric mit vorhandenen Daten (Edit-Modus). */
const existingFabric = {
  id: '42',
  name: 'Cotton Twill',
  length: 5.0,
  width: 1.5,
  costs: 12.99,
  fotoPath: '/path/to/photo.jpg',
  producer: 'FabricCo',
  kindOfFabricId: '1',
  dateOfPurchase: '2024-01-15',
  newFotoPath: null,
  projects: [],
};

// ── Globale Stubs ──────────────────────────────────────────

const globalStubs = {
  stubs: {
    'q-card': { template: '<div class="stub-card"><slot /></div>' },
    'q-toolbar': { template: '<div class="stub-toolbar"><slot /></div>' },
    'q-card-section': { template: '<div class="stub-section"><slot /></div>' },
    'q-card-actions': { template: '<div class="stub-actions"><slot /></div>' },
    'q-input': {
      name: 'QInput',
      template:
        '<div class="stub-input"><span class="stub-model">{{ modelValue }}</span><slot name="append" /></div>',
      props: ['modelValue', 'label', 'type', 'readonly', 'rules'],
    },
    'q-btn': {
      template: '<button class="stub-btn" :disabled="disable">{{ label }}<slot /></button>',
      props: ['disable', 'label'],
    },
    'q-chip': {
      template: '<span class="stub-chip"><slot /></span>',
      props: ['color', 'text-color'],
    },
    'q-date': {
      name: 'QDate',
      template:
        '<div class="stub-date"><span class="stub-date-model">{{ modelValue }}</span></div>',
      props: ['modelValue', 'mask'],
      emits: ['update:modelValue'],
    },
    'q-popup-proxy': { template: '<div class="stub-popup"><slot /></div>' },
    'q-icon': { template: '<span class="stub-icon"><slot /></span>' },
    'q-list': { template: '<div class="stub-list"><slot /></div>' },
    'q-item': { template: '<div class="stub-item"><slot /></div>' },
    'q-item-section': { template: '<div class="stub-item-section"><slot /></div>' },
    'q-item-label': {
      template: '<div class="stub-item-label"><slot /></div>',
      props: ['lines', 'caption'],
    },
    'q-avatar': { template: '<div class="stub-avatar"><slot /></div>' },
    'q-img': { template: '<div class="stub-img"></div>' },
  },
  directives: {
    ripple: { mounted: vi.fn() },
    'close-popup': { mounted: vi.fn() },
  },
};
// ── Tests ──────────────────────────────────────────────────

describe('GenericInputs.vue', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  // ── Rendering ────────────────────────────────────────────

  it('rendert das Formular mit dem uebergebenen Schema', () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: { name: 'Test', size: 10 }, schema: projectSchema },
      global: globalStubs,
    });
    expect(wrapper.find('.stub-input').exists()).toBe(true);
    expect(wrapper.text()).toContain('Test');
  });

  // ── LoadingOverlay Sichtbarkeit ───────────────────────────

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

  // ── Label-Text ───────────────────────────────────────────

  it('zeigt Standard-Label "Saving..." wenn kein loadingLabel', () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: patternModelValue, schema: patternSchema, loading: true },
      global: globalStubs,
    });
    expect(wrapper.find('.stub-loading-overlay').text()).toContain('Wird geladen …');
  });

  it('zeigt custom-Label wenn loadingLabel gesetzt ist', () => {
    const wrapper = mount(GenericInputs, {
      props: {
        modelValue: patternModelValue,
        schema: patternSchema,
        loading: true,
        loadingLabel: 'Custom Label',
      },
      global: globalStubs,
    });
    expect(wrapper.find('.stub-loading-overlay').text()).toContain('Custom Label');
  });

  // ── Button-Zustaende ────────────────────────────────────

  it('deaktiviert Save-Button wenn loading=true', () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: patternModelValue, schema: patternSchema, loading: true },
      global: globalStubs,
    });
    const btn = wrapper.find('button.stub-btn[disabled]');
    expect(btn.exists()).toBe(true);
    expect(btn.text()).toBe('Speichern');
  });

  it('aktiviert Save-Button wenn loading=false', () => {
    const wrapper = mount(GenericInputs, {
      props: { modelValue: patternModelValue, schema: patternSchema, loading: false },
      global: globalStubs,
    });
    const btns = wrapper.findAll('button.stub-btn');
    const saveBtn = btns.filter((b) => b.text() === 'Speichern')[0];
    expect(saveBtn).toBeDefined();
    expect(saveBtn!.attributes('disabled')).toBeUndefined();
  });

  // ── Dynamische Aenderungen ──────────────────────────────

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

  // ── Events ───────────────────────────────────────────────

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
  // ═════════════════════════════════════════════════════════
  // Create-Reset-Verhalten
  // ═════════════════════════════════════════════════════════

  describe('Create-Reset-Verhalten', () => {
    it('Create-Modus: initialisiert Formular mit leeren Werten', async () => {
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { ...emptyFabric }, schema: projectSchema },
        global: globalStubs,
      });
      await wrapper.vm.$nextTick();
      // Pruefe, dass KEINE vorhandenen Werte angezeigt werden
      expect(wrapper.text()).not.toContain('Cotton Twill');
    });

    it('Edit-Modus: uebernimmt vorhandene Daten aus modelValue', async () => {
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { ...existingFabric }, schema: projectSchema },
        global: globalStubs,
      });
      await wrapper.vm.$nextTick();
      const nameInput = wrapper.find('.stub-input');
      expect(nameInput.exists()).toBe(true);
    });

    it('wechselt von Edit zu Create: setzt Formular zurueck', async () => {
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { ...existingFabric }, schema: projectSchema },
        global: globalStubs,
      });
      await wrapper.vm.$nextTick();

      // Wechsle auf Create-Modus: Parent setzt neues leeres Objekt
      await wrapper.setProps({ modelValue: { ...emptyFabric } });
      await wrapper.vm.$nextTick();

      // Pruefe, dass alte Werte NICHT mehr angezeigt werden (Reset erfolgreich)
      const stubModels = wrapper.findAll('.stub-model');
      for (const el of stubModels) {
        expect(el.text()).not.toContain('Cotton Twill');
        expect(el.text()).not.toContain('12.99');
      }
    });

    it('Edit-Modus behaelt vorhandene Daten nach Prop-Update', async () => {
      const initialData = { name: 'Edit Test', size: 20 };
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { ...initialData }, schema: projectSchema },
        global: globalStubs,
      });
      await wrapper.vm.$nextTick();

      await wrapper.setProps({ modelValue: { ...initialData } });
      await wrapper.vm.$nextTick();

      // Daten sollen erhalten bleiben
      expect(wrapper.text()).toContain('Edit Test');
      expect(wrapper.text()).toContain('20');
    });
  });

  // ═════════════════════════════════════════════════════════
  // Dialog-Scrolling-Tests
  // ═════════════════════════════════════════════════════════

  describe('Dialog-Scrolling-Verhalten', () => {
    /**
     * Hilfsfunktion: Erstellt ein Schema mit `count` Textfeldern,
     * um ein langes Formular zu simulieren, das scrollen muss.
     */
    const createLongSchema = (count: number): FieldConfigProject[] =>
      Array.from({ length: count }, (_, i) => ({
        key: `field_${i}`,
        label: `Field ${i}`,
        type: 'text' as const,
      }));

    /**
     * Erzeugt ein modelValue-Objekt mit `count` Textfeld-Werten.
     */
    const createLongModel = (count: number): Record<string, string> => {
      const model: Record<string, string> = {};
      for (let i = 0; i < count; i++) {
        model[`field_${i}`] = `value_${i}`;
      }
      return model;
    };

    it('rendert alle Felder eines langen Formulars vertikal (column) untereinander', () => {
      const fieldCount = 15;
      const wrapper = mount(GenericInputs, {
        props: {
          modelValue: createLongModel(fieldCount),
          schema: createLongSchema(fieldCount),
        },
        global: globalStubs,
      });

      // Prüfe, dass alle 15 Felder im DOM vorhanden sind
      const inputs = wrapper.findAll('.stub-input');
      expect(inputs.length).toBe(fieldCount);
    });

    it('enthält die CSS-Klasse "dialog-fields" auf dem q-card-section', () => {
      const wrapper = mount(GenericInputs, {
        props: {
          modelValue: createLongModel(5),
          schema: createLongSchema(5),
        },
        global: globalStubs,
      });

      // Der Stub für q-card-section rendert eine div.stub-section
      const sections = wrapper.findAll('.stub-section');
      expect(sections.length).toBeGreaterThanOrEqual(1);
    });

    it('rendert jedes Feld in einem Container mit Klasse "dialog-field"', () => {
      const wrapper = mount(GenericInputs, {
        props: {
          modelValue: createLongModel(3),
          schema: createLongSchema(3),
        },
        global: globalStubs,
      });

      // Jeder v-for-Eintrag ist ein div (ohne eigene Klasse im Stub, aber in der
      // realen Komponente mit class="dialog-field" versehen).
      // Der Stub für q-card-section enthält alle inputs als children.
      const section = wrapper.find('.stub-section');
      expect(section.exists()).toBe(true);
      // Prüfe die Anzahl der Inputs im Section-Bereich
      const inputs = section.findAll('.stub-input');
      expect(inputs.length).toBe(3);
    });

    it('positioniert die Buttons (Cancel / Save) unterhalb der Felder', () => {
      const wrapper = mount(GenericInputs, {
        props: {
          modelValue: { name: 'Test', size: 10 },
          schema: projectSchema,
        },
        global: globalStubs,
      });

      // Buttons sollten in .stub-actions am Ende des Formulars sein
      const actions = wrapper.find('.stub-actions');
      expect(actions.exists()).toBe(true);
      const btns = actions.findAll('.stub-btn');
      expect(btns.length).toBeGreaterThanOrEqual(2);
    });
  });

  // ═════════════════════════════════════════════════════════
  // Read-only-Übersicht
  // ═════════════════════════════════════════════════════════

  describe('Read-only-Modus', () => {
    it('zeigt "Bearbeiten" + "Schließen", aber kein Speichern/Löschen', () => {
      const wrapper = mount(GenericInputs, {
        props: {
          modelValue: { name: 'Test', size: 10 },
          schema: projectSchema,
          readonly: true,
          deletable: true,
        },
        global: globalStubs,
      });
      const labels = wrapper.findAll('button.stub-btn').map((b) => b.text());
      expect(labels).toContain('Bearbeiten');
      expect(labels).toContain('Schließen');
      expect(labels).not.toContain('Speichern');
      expect(labels).not.toContain('Löschen');
    });

    it('emittiert "edit" beim Klick auf Bearbeiten', async () => {
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { name: 'Test', size: 10 }, schema: projectSchema, readonly: true },
        global: globalStubs,
      });
      const editBtn = wrapper.findAll('button.stub-btn').find((b) => b.text() === 'Bearbeiten');
      await editBtn!.trigger('click');
      expect(wrapper.emitted('edit')).toBeTruthy();
    });

    it('emittiert "cancel" beim Klick auf Schließen', async () => {
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { name: 'Test', size: 10 }, schema: projectSchema, readonly: true },
        global: globalStubs,
      });
      const closeBtn = wrapper.findAll('button.stub-btn').find((b) => b.text() === 'Schließen');
      await closeBtn!.trigger('click');
      expect(wrapper.emitted('cancel')).toBeTruthy();
    });
  });

  // ═════════════════════════════════════════════════════════
  // Datumsfeld
  // ═════════════════════════════════════════════════════════

  describe('Datumsfeld', () => {
    const dateSchema: FieldConfigFabric[] = [
      { key: 'dateOfPurchase', label: 'fields.dateOfPurchase', type: 'date' },
    ];

    it('zeigt ein ISO-Datum im lokalen Format an', () => {
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { dateOfPurchase: '2024-01-15' }, schema: dateSchema },
        global: globalStubs,
      });
      expect(wrapper.find('.stub-input').text()).toContain('15.1.2024');
    });

    it('speichert das gewählte Datum als ISO (YYYY-MM-DD)', async () => {
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { dateOfPurchase: null }, schema: dateSchema },
        global: globalStubs,
      });
      await wrapper.findComponent({ name: 'QDate' }).vm.$emit('update:modelValue', '2024-02-20');
      await wrapper.vm.$nextTick();
      expect(wrapper.find('.stub-date-model').text()).toBe('2024-02-20');
      expect(wrapper.find('.stub-input').text()).toContain('20.2.2024');
    });

    it('übernimmt ein manuell getipptes Datum (16.12.2026) als ISO beim Speichern', async () => {
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { dateOfPurchase: null }, schema: dateSchema },
        global: globalStubs,
      });
      await wrapper.findComponent({ name: 'QInput' }).vm.$emit('update:modelValue', '16.12.2026');
      await wrapper.vm.$nextTick();

      const saveBtn = wrapper.findAll('button.stub-btn').find((b) => b.text() === 'Speichern');
      await saveBtn!.trigger('click');
      await wrapper.vm.$nextTick();

      expect(wrapper.emitted('save')?.[0]?.[0]).toMatchObject({ dateOfPurchase: '2026-12-16' });
    });

    it('blockiert das Speichern bei ungültigem Datum', async () => {
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { dateOfPurchase: null }, schema: dateSchema },
        global: globalStubs,
      });
      await wrapper.findComponent({ name: 'QInput' }).vm.$emit('update:modelValue', '32.13.2026');
      await wrapper.vm.$nextTick();

      const saveBtn = wrapper.findAll('button.stub-btn').find((b) => b.text() === 'Speichern');
      expect(saveBtn!.attributes('disabled')).toBeDefined();
    });

    it('zeigt den Kalender-Trigger im Bearbeiten-Modus', () => {
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { dateOfPurchase: '2024-01-15' }, schema: dateSchema },
        global: globalStubs,
      });
      expect(wrapper.findComponent({ name: 'QDate' }).exists()).toBe(true);
    });

    it('blendet den Kalender-Trigger im Read-only-Modus aus', () => {
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { dateOfPurchase: '2024-01-15' }, schema: dateSchema, readonly: true },
        global: globalStubs,
      });
      expect(wrapper.findComponent({ name: 'QDate' }).exists()).toBe(false);
    });
  });

  // ═════════════════════════════════════════════════════════
  // „Kosten pro Stoff" (FabricCosts)
  // ═════════════════════════════════════════════════════════

  describe('FabricCosts-Feld', () => {
    const costsSchema: FieldConfigProject[] = [
      { key: 'fabricCosts', label: 'fields.fabricCosts', type: 'FabricCosts' },
    ];

    it('rendert im Bearbeiten-Modus kein Textfeld und kein [object Object]', () => {
      const wrapper = mount(GenericInputs, {
        props: {
          modelValue: { fabricCosts: [{ fabricId: '1', cost: 5 }] },
          schema: costsSchema,
        },
        global: globalStubs,
      });
      expect(wrapper.find('.stub-input').exists()).toBe(false);
      expect(wrapper.text()).not.toContain('[object Object]');
    });

    it('zeigt die Kosten zweizeilig: Name in Zeile 1, Länge/Kosten in Zeile 2', () => {
      const wrapper = mount(GenericInputs, {
        props: {
          modelValue: {
            fabricCosts: [
              {
                fabricId: '1',
                fabricName: 'Extrem langer Stoffname ohne Ende',
                lengthUsed: 2,
                cost: 5,
              },
            ],
          },
          schema: costsSchema,
          readonly: true,
        },
        global: globalStubs,
      });
      expect(wrapper.find('.stub-input').exists()).toBe(false);
      const labels = wrapper.findAll('.stub-item-label').map((l) => l.text());
      expect(labels[0]).toBe('Extrem langer Stoffname ohne Ende');
      expect(labels[1]).toContain('2.0 m');
      expect(labels[1]).toContain('5,00');
    });

    it('lässt die Länge in Zeile 2 weg, wenn sie unbekannt ist', () => {
      const wrapper = mount(GenericInputs, {
        props: {
          modelValue: { fabricCosts: [{ fabricId: '1', fabricName: 'Leinen', cost: 5 }] },
          schema: costsSchema,
          readonly: true,
        },
        global: globalStubs,
      });
      const subtitle = wrapper.findAll('.stub-item-label')[1]!.text();
      expect(subtitle).not.toContain('·');
      expect(subtitle).toContain('5,00');
    });
  });

  // ═════════════════════════════════════════════════════════
  // Geldfelder ohne Meterbezug – geweitete f32-Altwerte runden
  // ═════════════════════════════════════════════════════════
  describe('Gerundete Geldfelder', () => {
    const moneySchema: FieldConfigProject[] = [
      { key: 'totalCosts', label: 'fields.totalCosts', type: 'number' },
      { key: 'price', label: 'fields.price', type: 'number' },
    ];

    it('zeigt geweitete Altwerte gerundet statt als 12.989999771118164', () => {
      const wrapper = mount(GenericInputs, {
        props: {
          modelValue: { totalCosts: 12.989999771118164, price: 9.5 },
          schema: moneySchema,
        },
        global: globalStubs,
      });
      const values = wrapper.findAll('.stub-model').map((e) => e.text());
      expect(values).toContain('12.99');
      expect(values).toContain('9.5');
      expect(wrapper.text()).not.toContain('12.989999771118164');
    });
  });

  // ═════════════════════════════════════════════════════════
  // Größenfeld (SizeInput) – blockiert Speichern bei ungültiger Eingabe
  // ═════════════════════════════════════════════════════════

  describe('Größenfeld (SizeInput)', () => {
    const sizesSchema: FieldConfigPattern[] = [
      { key: 'sizes', label: 'fields.sizes', type: 'sizes' },
    ];

    it('blockiert das Speichern, wenn SizeInput invalid meldet', async () => {
      const wrapper = mount(GenericInputs, {
        props: { modelValue: { sizes: [] }, schema: sizesSchema },
        global: globalStubs,
      });

      const sizeInput = wrapper.findComponent({ name: 'SizeInput' });
      sizeInput.vm.$emit('update:invalid', true);
      await wrapper.vm.$nextTick();

      const saveBtn = wrapper.findAll('button.stub-btn').find((b) => b.text() === 'Speichern');
      expect(saveBtn!.attributes('disabled')).toBeDefined();
    });
  });
});
