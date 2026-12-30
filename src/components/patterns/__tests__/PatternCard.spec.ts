/**
 * Tests für die PatternCard-Komponente.
 *
 * Prüft die Darstellung von Pattern-Details, die `activate`-Meldung
 * (Klick/Tastatur), die `selected`-Markierung, die PDF-Vorschau-Quick-Action
 * und die Sichtbarkeit des Ladeindikators.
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
    },
    directives: {
      ripple: {
        mounted: vi.fn(),
      },
    },
  };

  const samplePattern: Pattern = {
    id: '1',
    name: 'Test Pattern',
    designer: 'Test Designer',
    price: 10.99,
    projects: [],
    sizes: [],
    categories: [],
    folderId: null,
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

  // ─── Aktivierung (activate) ──────────────────────────────────

  it('emittiert activate mit der Pattern-ID beim Kartenklick', async () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: { ...samplePattern, id: '7' }, readonly: false },
      global: globalStubs,
    });

    await wrapper.find('.stub-card').trigger('click');

    expect(wrapper.emitted('activate')?.[0]).toEqual(['7']);
  });

  it('emittiert KEIN activate bei readonly=true', async () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: samplePattern, readonly: true },
      global: globalStubs,
    });

    await wrapper.find('.stub-card').trigger('click');

    expect(wrapper.emitted('activate')).toBeUndefined();
  });

  it('emittiert activate bei Enter und Space (Tastatur)', async () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: { ...samplePattern, id: '9' }, readonly: false },
      global: globalStubs,
    });

    const card = wrapper.find('.stub-card');
    await card.trigger('keydown', { key: 'Enter' });
    await card.trigger('keydown', { key: ' ' });

    expect(wrapper.emitted('activate')).toEqual([['9'], ['9']]);
  });

  it('ist fokussierbar und als Button ausgezeichnet', () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: samplePattern, readonly: false },
      global: globalStubs,
    });

    const card = wrapper.find('[role="button"]');
    expect(card.exists()).toBe(true);
    expect(card.attributes('tabindex')).toBe('0');
  });

  // ─── Auswahl-Markierung ─────────────────────────────────────

  it('markiert die ausgewählte Karte', () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: samplePattern, readonly: false, selected: true },
      global: globalStubs,
    });

    expect(wrapper.find('.selected-card').exists()).toBe(true);
  });

  it('markiert eine nicht ausgewählte Karte nicht', () => {
    const wrapper = mount(PatternCard, {
      props: { pattern: samplePattern, readonly: false, selected: false },
      global: globalStubs,
    });

    expect(wrapper.find('.selected-card').exists()).toBe(false);
  });

  // ─── PDF-Vorschau (darf keine Auswahl auslösen) ─────────────

  it('öffnet die PDF-Vorschau über die Quick-Action, ohne activate zu emittieren', async () => {
    const wrapper = mount(PatternCard, {
      props: {
        pattern: { ...samplePattern, filePaths: ['/data/pattern/a.pdf'] },
        readonly: false,
      },
      global: globalStubs,
    });

    await wrapper.find('.stub-btn').trigger('click');
    await wrapper.vm.$nextTick();

    expect(wrapper.findComponent({ name: 'PdfPreview' }).props('modelValue')).toBe(true);
    expect(wrapper.emitted('activate')).toBeUndefined();
  });

  it('emittiert KEIN activate, wenn eine Kind-Aktion per Tastatur bedient wird', async () => {
    const wrapper = mount(PatternCard, {
      props: {
        pattern: { ...samplePattern, id: '5', filePaths: ['/data/pattern/a.pdf'] },
        readonly: false,
      },
      global: globalStubs,
    });

    const action = wrapper.find('.stub-btn');
    await action.trigger('keydown', { key: 'Enter' });
    await action.trigger('keydown', { key: ' ' });

    expect(wrapper.emitted('activate')).toBeUndefined();
  });
});
