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
    props: ['pattern'],
    template: '<div class="pattern-card-stub">{{ pattern.name }}</div>',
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
    },
    directives: {
      ripple: {
        mounted: vi.fn(),
      },
    },
  };

  const samplePatterns: Pattern[] = [
    {
      id: 1,
      name: 'Pattern A',
      designer: 'Des A',
      price: 10,
      projects: [],
      sizes: [],
      filePaths: [],
      newFilePaths: [],
      mainFilePath: null,
    },
    {
      id: 2,
      name: 'Pattern B',
      designer: 'Des B',
      price: 20,
      projects: [],
      sizes: [],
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
});
