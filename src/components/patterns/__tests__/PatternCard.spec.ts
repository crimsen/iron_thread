/**
 * Tests für die PatternCard-Komponente.
 *
 * Prüft die Darstellung von Pattern-Details, das Öffnen des Edit-Dialogs,
 * das Speichern mit LoadingOverlay und die Sichtbarkeit des Ladeindikators.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import type * as Utils from 'src/utils';
import PatternCard from 'src/components/patterns/PatternCard.vue';
import { usePatternStore } from 'src/stores/patternStore';
import type { Pattern } from 'src/types/extendedPattern';

// API-Mocks (für den Store)
vi.mock('src/api/pattern', () => ({
  patternApi: {
    getAll: vi.fn().mockResolvedValue([]),
    save: vi.fn(),
    deletePattern: vi.fn(),
  },
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
  convertFileSrc: vi.fn(),
}));

// Keep the real `formatCurrency`, stub only the thumbnail heal (no real PDF render).
vi.mock('src/utils', async (importOriginal) => ({
  ...(await importOriginal<typeof Utils>()),
  ensurePdfThumbnail: vi.fn(() => Promise.resolve(true)),
}));

// GenericInputs als Stub
vi.mock('src/components/generic/GenericInputs.vue', () => ({
  default: {
    name: 'GenericInputs',
    props: ['modelValue', 'schema', 'title', 'deletable', 'loading', 'loadingLabel'],
    template: [
      '<div class="generic-inputs-stub">',
      '<span class="loading-state">{{ loading ? "loading" : "idle" }}</span>',
      '<button class="save-btn" @click="$emit(\'save\', modelValue, undefined)">Save</button>',
      '<button class="cancel-btn" @click="$emit(\'cancel\')">Cancel</button>',
      '<button class="delete-btn" @click="$emit(\'delete\', modelValue)">Delete</button>',
      '</div>',
    ].join(''),
    emits: ['save', 'cancel', 'delete'],
  },
}));

// LoadingOverlay als Stub
vi.mock('src/components/generic/LoadingOverlay.vue', () => ({
  default: {
    name: 'LoadingOverlay',
    props: ['loading', 'label', 'absolute'],
    template:
      '<div v-if="loading" class="loading-overlay-stub" data-label="{{ label }}">{{ label }}</div>',
  },
}));

// PdfThumbnail als Stub
vi.mock('src/components/patterns/PdfThumbnail.vue', () => ({
  default: {
    name: 'PdfThumbnail',
    props: ['filePath', 'fileCount'],
    template: '<div class="pdf-thumbnail-stub"></div>',
  },
}));

// PdfPreview als Stub
vi.mock('src/components/patterns/PdfPreview.vue', () => ({
  default: {
    name: 'PdfPreview',
    props: ['filePath', 'modelValue'],
    template: '<div class="pdf-preview-stub"></div>',
  },
}));
describe('PatternCard.vue', () => {
  /** Gemeinsame globale Stubs und Direktiven für alle Tests */
  const globalStubs = {
    stubs: {
      'q-card': {
        template: '<div class="stub-card"><slot /></div>',
      },
      'q-card-section': { template: '<div class="stub-card-section"><slot /></div>' },
      'q-input': {
        template:
          '<div class="stub-input"><span class="stub-model">{{ modelValue }}</span><label>{{ label }}</label></div>',
        props: ['modelValue', 'label', 'readonly'],
      },
      'q-icon': { template: '<span class="stub-icon">{{ name }}</span>', props: ['name'] },
      'q-chip': { template: '<span class="stub-chip"><slot /></span>' },
      'q-btn': {
        template: '<button class="stub-btn" :disabled="disabled"><slot /></button>',
        props: ['disabled', 'label'],
      },
      'q-dialog': {
        template: '<div class="stub-dialog" v-if="modelValue !== false"><slot /></div>',
        props: ['modelValue'],
      },
    },
    directives: {
      ripple: {
        mounted: vi.fn(),
      },
    },
  };

  const samplePattern: Pattern = {
    id: 1,
    name: 'Test Pattern',
    designer: 'Test Designer',
    price: 10.99,
    projects: [],
    sizes: [],
    filePaths: [],
    newFilePaths: [],
    mainFilePath: null,
  };

  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it('rendert Pattern-Details korrekt', () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: samplePattern },
      global: globalStubs,
    });

    expect(wrapper.text()).toContain('Test Pattern');
    expect(wrapper.text()).toContain('Test Designer');
    expect(wrapper.text()).toContain('10,99');
  });

  // Regression #23: fehlende Thumbnails der Muster-PDFs werden beim Mounten geheilt.
  it('heilt fehlende PDF-Thumbnails des Musters beim Mounten', async () => {
    const utils = await import('src/utils');
    mount(PatternCard, {
      props: {
        pattern: { ...samplePattern, filePaths: ['/data/pattern/a.pdf', '/data/pattern/b.pdf'] },
      },
      global: globalStubs,
    });
    await new Promise((resolve) => setTimeout(resolve, 0));

    expect(utils.ensurePdfThumbnail).toHaveBeenCalledWith('/data/pattern/a.pdf');
    expect(utils.ensurePdfThumbnail).toHaveBeenCalledWith('/data/pattern/b.pdf');
  });

  it('rendert Bereiche als EINEN Chip und Labels einzeln, gruppiert', () => {
    const wrapper = mount(PatternCard, {
      props: {
        pattern: {
          ...samplePattern,
          sizes: [
            { kind: 'range', from: '110', to: '162', step: null, group: 'men' },
            { kind: 'label', value: '50', group: 'men' },
            { kind: 'label', value: '20', group: 'women' },
            { kind: 'label', value: '20', group: 'kids' },
          ],
        },
      },
      global: globalStubs,
    });

    // Group headings are rendered.
    expect(wrapper.text()).toContain('Herren');
    expect(wrapper.text()).toContain('Damen');
    expect(wrapper.text()).toContain('Kinder');
    // The range collapses to one chip; labels stay individual.
    const chips = wrapper.findAll('.stub-chip').map((c) => c.text());
    expect(chips).toEqual(['110–162', '50', '20', '20']);
    expect(chips).not.toContain('162-110');
  });

  it('begrenzt viele Labels auf 6 plus "+n", behält aber Bereichs-Chips', () => {
    const wrapper = mount(PatternCard, {
      props: {
        pattern: {
          ...samplePattern,
          sizes: [
            { kind: 'range', from: '110', to: '162', step: null, group: 'men' },
            ...Array.from({ length: 8 }, (_, i) => ({
              kind: 'label' as const,
              value: `L${i}`,
              group: 'men' as const,
            })),
          ],
        },
      },
      global: globalStubs,
    });

    const chips = wrapper.findAll('.stub-chip').map((c) => c.text());
    // Range chip is always kept; the 8 labels cap at 6 (+2 remainder).
    expect(chips[0]).toBe('110–162');
    expect(chips).toHaveLength(8); // 6 labels + range + "+n"
    expect(chips.at(-1)).toBe('+2');
  });

  it('zeigt kein LoadingOverlay im Ruhezustand', () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: samplePattern },
      global: globalStubs,
    });

    // Im Ruhezustand ist isSaving = false → kein LoadingOverlay
    expect(wrapper.find('.loading-overlay-stub').exists()).toBe(false);
  });

  it('zeigt LoadingOverlay, wenn isSaving im Store true ist', async () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: samplePattern },
      global: globalStubs,
    });

    const store = usePatternStore();
    store.isSaving = true;
    await wrapper.vm.$nextTick();

    // LoadingOverlay sollte jetzt sichtbar sein
    expect(wrapper.find('.loading-overlay-stub').exists()).toBe(true);
  });

  it('versteckt LoadingOverlay, wenn isSaving wieder false wird', async () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: samplePattern },
      global: globalStubs,
    });

    const store = usePatternStore();

    // isSaving einschalten
    store.isSaving = true;
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.loading-overlay-stub').exists()).toBe(true);

    // isSaving ausschalten
    store.isSaving = false;
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.loading-overlay-stub').exists()).toBe(false);
  });

  it('zeigt den Label-Text "Wird gespeichert …" während isSaving aktiv ist', async () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: samplePattern },
      global: globalStubs,
    });

    const store = usePatternStore();
    store.isSaving = true;
    await wrapper.vm.$nextTick();

    expect(wrapper.text()).toContain('Wird gespeichert …');
  });

  it('übergibt isSaving als loading-Prop an GenericInputs', async () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: samplePattern, readonly: false },
      global: globalStubs,
    });

    const store = usePatternStore();

    // Klick auf die Karte öffnet den Dialog
    await wrapper.find('.stub-card').trigger('click');
    await wrapper.vm.$nextTick();

    // GenericInputs sollte den loading-Status anzeigen
    expect(wrapper.text()).toContain('idle');

    // isSaving aktivieren
    store.isSaving = true;
    await wrapper.vm.$nextTick();

    // GenericInputs sollte den loading-Status anzeigen
    expect(wrapper.text()).toContain('loading');
  });

  it('reagiert auf isSaving-Wechsel während der Dialog geöffnet ist', async () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: samplePattern, readonly: false },
      global: globalStubs,
    });

    const store = usePatternStore();

    // Dialog öffnen
    await wrapper.find('.stub-card').trigger('click');
    await wrapper.vm.$nextTick();

    // GenericInputs sollte zuerst "idle" zeigen
    expect(wrapper.text()).toContain('idle');

    // Nach isSaving=true sollte "loading" angezeigt werden
    store.isSaving = true;
    await wrapper.vm.$nextTick();
    expect(wrapper.text()).toContain('loading');

    // Nach isSaving=false wieder "idle"
    store.isSaving = false;
    await wrapper.vm.$nextTick();
    expect(wrapper.text()).toContain('idle');
  });
});
