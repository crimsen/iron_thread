/**
 * Tests für die PatternsList-Komponente.
 *
 * Prüft das Rendering der Liste, den Leerzustand, den Ladeindikator
 * und die korrekte Darstellung der LoadingOverlay-Komponente.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import PatternsList from 'src/components/patterns/PatternsList.vue';
import { usePatternStore } from 'src/stores/patternStore';
import { useSettingsStore } from 'src/stores/settingsStore';
import type { Pattern } from 'src/types/extendedPattern';

// Hilfsfunktion, um alle ausstehenden Mikrotasks zu leeren
function flushPromises() {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

// API-Mocks (für den Store)
const { mockGetAll, mockSave, mockDelete } = vi.hoisted(() => ({
  mockGetAll: vi.fn().mockResolvedValue([] as Pattern[]),
  mockSave: vi.fn(),
  mockDelete: vi.fn(),
}));

vi.mock('src/api/pattern', () => ({
  patternApi: {
    getAll: mockGetAll,
    save: mockSave,
    deletePattern: mockDelete,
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

// PatternCard und LoadingOverlay als Stubs
vi.mock('src/components/patterns/PatternCard.vue', () => ({
  default: {
    name: 'PatternCard',
    props: ['pattern', 'selected'],
    emits: ['activate'],
    template:
      '<div class="pattern-card-stub" data-focusable-card tabindex="0" role="button" :class="{ \'selected-card\': selected }" @click="$emit(\'activate\', pattern.id)">{{ pattern.name }}</div>',
  },
}));

vi.mock('src/components/generic/LoadingOverlay.vue', () => ({
  default: {
    name: 'LoadingOverlay',
    props: ['loading', 'label', 'absolute'],
    template: '<div v-if="loading" class="loading-overlay-stub">{{ label }}</div>',
  },
}));

describe('PatternsList.vue', () => {
  /** Gemeinsame globale Stubs und Direktiven für alle Tests */
  const globalStubs = {
    stubs: {
      'q-icon': { template: '<span class="stub-icon">{{ name }}</span>', props: ['name'] },
      'q-btn': { template: '<button class="stub-btn"><slot /></button>' },
      'q-list': { template: '<div class="stub-list"><slot /></div>' },
      'q-item': { template: '<div class="stub-item"><slot /></div>' },
      'q-item-section': { template: '<div class="stub-section"><slot /></div>' },
      'q-item-label': { template: '<div class="stub-label"><slot /></div>' },
      'q-avatar': { template: '<div class="stub-avatar"><slot /></div>' },
      'q-btn-toggle': {
        name: 'QBtnToggle',
        props: ['modelValue', 'options'],
        emits: ['update:modelValue'],
        template: '<div class="stub-toggle" />',
      },
    },
    directives: {
      ripple: {
        mounted: vi.fn(),
      },
    },
  };

  const samplePatterns: Pattern[] = [
    {
      id: '1',
      name: 'Pattern A',
      designer: 'Des A',
      price: 10,
      projects: [],
      sizes: [],
      categories: [],
      folderId: null,
      filePaths: [],
      newFilePaths: [],
      mainFilePath: null,
    },
    {
      id: '2',
      name: 'Pattern B',
      designer: 'Des B',
      price: 20,
      projects: [],
      sizes: [],
      categories: [],
      folderId: null,
      filePaths: [],
      newFilePaths: [],
      mainFilePath: null,
    },
  ];

  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    // Standard-Mock: API gibt leeres Array zurück
    mockGetAll.mockResolvedValue([]);
    useSettingsStore().patternView = 'grid';
  });

  /**
   * Mountet die Komponente, WARTET aber NICHT auf die asynchrone onBeforeMount-Ladung.
   * Die Komponente ist gerendert, aber die Daten werden noch geladen.
   * Nützlich für Tests, die den isLoading-Zustand prüfen wollen.
   */
  function mountSync() {
    return mount(PatternsList, {
      global: globalStubs,
    });
  }

  /**
   * Mountet die Komponente und wartet, bis die onBeforeMount-Async-Ladevorgänge
   * vollständig abgeschlossen sind und Vue die Änderungen gerendert hat.
   * Danach wird der Store-Status überschrieben, um Tests zu ermöglichen,
   * die einen bestimmten Zustand prüfen.
   */
  async function mountAndSetState(storeOverrides: {
    isLoading?: boolean;
    hasError?: string | null;
    patterns?: Pattern[];
  }) {
    const wrapper = mount(PatternsList, {
      global: globalStubs,
    });
    // Warte auf alle Mikrotasks (Promise-Resolutions) und Vue-Updates
    await flushPromises();
    await wrapper.vm.$nextTick();

    // Store-Zustand überschreiben
    const store = usePatternStore();
    if (storeOverrides.isLoading !== undefined) store.isLoading = storeOverrides.isLoading;
    if (storeOverrides.hasError !== undefined) store.hasError = storeOverrides.hasError;
    if (storeOverrides.patterns !== undefined) store.patterns = storeOverrides.patterns;

    // Auf Vue-Update warten
    await wrapper.vm.$nextTick();
    return wrapper;
  }

  it('zeigt einen Ladeindikator (LoadingOverlay), während isLoading true ist', async () => {
    // Verwende einen Promise, der nie aufgelöst wird, damit isLoading true bleibt
    mockGetAll.mockReturnValue(new Promise(() => {}));

    const wrapper = mountSync();

    // LoadingOverlay sollte den Label-Text anzeigen
    expect(wrapper.text()).toContain('Schnittmuster werden geladen …');
  });

  it('zeigt keinen Ladeindikator, wenn isLoading false ist', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      patterns: [],
    });

    expect(wrapper.text()).not.toContain('Wird geladen …');
  });

  it('zeigt einen leeren Zustand an, wenn keine Patterns existieren', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      patterns: [],
    });

    expect(wrapper.text()).toContain('Noch keine Schnittmuster angelegt');
    expect(wrapper.text()).toContain('Tippe auf „+“, um dein erstes Schnittmuster hinzuzufügen.');
  });

  it('rendert alle Patterns als PatternCard-Komponenten', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      patterns: [...samplePatterns],
    });

    // Beide Pattern-Namen sollten im gerenderten HTML vorkommen
    expect(wrapper.text()).toContain('Pattern A');
    expect(wrapper.text()).toContain('Pattern B');
  });

  it('zeigt vorhandene PatternCards weiter an, wenn isLoading true ist (kein Overlay)', async () => {
    const wrapper = await mountAndSetState({
      isLoading: true,
      hasError: null,
      patterns: [...samplePatterns],
    });

    // Daten bleiben sichtbar; kein Lade-Overlay bei vorhandenen Daten
    expect(wrapper.text()).toContain('Pattern A');
    expect(wrapper.text()).toContain('Pattern B');
    expect(wrapper.text()).not.toContain('Schnittmuster werden geladen …');
  });

  it('zeigt das LoadingOverlay mit absolute-Positionierung', async () => {
    mockGetAll.mockReturnValue(new Promise(() => {}));

    const wrapper = mountSync();

    // Komponente enthält LoadingOverlay mit label
    expect(wrapper.html()).toContain('loading-overlay-stub');
  });

  // ─── Master-Detail: Aktivierung und Auswahl ─────────────────

  it('leitet activate mit der Pattern-ID weiter', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      patterns: [...samplePatterns],
    });

    await wrapper.find('.pattern-card-stub').trigger('click');

    expect(wrapper.emitted('activate')?.[0]).toEqual(['1']);
  });

  it('markiert die ausgewaehlte Karte ueber selectedId', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      patterns: [...samplePatterns],
    });

    await wrapper.setProps({ selectedId: '2' });
    await wrapper.vm.$nextTick();

    const selected = wrapper.findAll('.selected-card');
    expect(selected).toHaveLength(1);
    expect(selected[0]!.text()).toContain('Pattern B');
  });

  it('nutzt ohne Split-View das urspruengliche Raster', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      patterns: [...samplePatterns],
    });

    expect(wrapper.find('.col-md-4').exists()).toBe(true);
  });

  it('schaltet im Split-View auf col-12 col-lg-6', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      patterns: [...samplePatterns],
    });

    await wrapper.setProps({ splitView: true });
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.col-12.col-lg-6').exists()).toBe(true);
  });

  // ─── Ansicht-Umschalter: Raster ↔ Liste ─────────────────────

  it('zeigt standardmaessig das Raster', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      patterns: [...samplePatterns],
    });

    expect(wrapper.find('.col-md-4').exists()).toBe(true);
    expect(wrapper.find('.stub-list').exists()).toBe(false);
  });

  it('schaltet ueber den Umschalter auf die kompakte Liste um', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      patterns: [...samplePatterns],
    });

    wrapper.findComponent({ name: 'QBtnToggle' }).vm.$emit('update:modelValue', 'list');
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-list').exists()).toBe(true);
    expect(wrapper.find('.col-md-4').exists()).toBe(false);
    expect(useSettingsStore().patternView).toBe('list');
  });

  it('leitet activate aus der Listenzeile weiter', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      patterns: [...samplePatterns],
    });

    wrapper.findComponent({ name: 'QBtnToggle' }).vm.$emit('update:modelValue', 'list');
    await wrapper.vm.$nextTick();

    await wrapper.find('.stub-item').trigger('click');

    expect(wrapper.emitted('activate')?.[0]).toEqual(['1']);
  });

  it('markiert die ausgewaehlte Listenzeile ueber selectedId', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      patterns: [...samplePatterns],
    });

    await wrapper.setProps({ selectedId: '2' });
    wrapper.findComponent({ name: 'QBtnToggle' }).vm.$emit('update:modelValue', 'list');
    await wrapper.vm.$nextTick();

    const selected = wrapper.findAll('.stub-item.selected-card');
    expect(selected).toHaveLength(1);
    expect(selected[0]!.text()).toContain('Pattern B');
  });

  // ─── Fokus-Navigation: ↑/↓ ──────────────────────────────────

  it('verschiebt den Fokus mit Pfeil runter/hoch', async () => {
    const wrapper = mount(PatternsList, { global: globalStubs, attachTo: document.body });
    await flushPromises();
    await wrapper.vm.$nextTick();

    const store = usePatternStore();
    store.patterns = [...samplePatterns];
    await wrapper.vm.$nextTick();

    const cards = wrapper.findAll('[data-focusable-card]');
    expect(cards).toHaveLength(2);

    (cards[0]!.element as HTMLElement).focus();
    await cards[0]!.trigger('keydown', { key: 'ArrowDown' });
    expect(document.activeElement).toBe(cards[1]!.element);

    await cards[1]!.trigger('keydown', { key: 'ArrowUp' });
    expect(document.activeElement).toBe(cards[0]!.element);

    wrapper.unmount();
  });
});
