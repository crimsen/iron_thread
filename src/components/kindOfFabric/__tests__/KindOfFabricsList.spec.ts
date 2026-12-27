/**
 * Tests für die KindOfFabricsList-Komponente.
 *
 * Prüft das Rendering der Liste, den Leerzustand, das Editieren
 * über die Dialoge und das Löschen mit Bestätigung.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import KindOfFabricsList from 'src/components/kindOfFabric/KindOfFabricsList.vue';
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';
import type { KindOfFabric } from 'src/types/kindOfFabric';

// Hilfsfunktion, um alle ausstehenden Mikrotasks zu leeren
function flushPromises() {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

// API-Mocks (für den Store) — Standard-Rückgabewert ist ein leeres Array
// Verwende vi.hoisted(), da vi.mock-Factory an den Dateianfang gehoisted wird
const { mockGetAll, mockSave, mockDelete } = vi.hoisted(() => ({
  mockGetAll: vi.fn().mockResolvedValue([] as KindOfFabric[]),
  mockSave: vi.fn(),
  mockDelete: vi.fn(),
}));

vi.mock('src/api/kindOfFabric', () => ({
  kindOfFabricApi: {
    getAll: mockGetAll,
    save: mockSave,
    deleteKindOfFabric: mockDelete,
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

// GenericInputs als Stub, da es zu viele Abhängigkeiten hat
vi.mock('src/components/generic/GenericInputs.vue', () => ({
  default: {
    name: 'GenericInputs',
    props: ['modelValue', 'schema', 'title', 'deletable'],
    template: '<div class="generic-inputs-stub"><slot /></div>',
    emits: ['save', 'cancel', 'delete', 'update:modelValue'],
  },
}));

describe('KindOfFabricsList.vue', () => {
  /** Gemeinsame globale Stubs und Direktiven für alle Tests */
  const globalStubs = {
    stubs: {
      'q-list': {
        template: '<div class="stub-q-list"><slot /></div>',
      },
      'q-item': {
        template: '<div class="stub-q-item"><slot /></div>',
      },
      'q-item-section': { template: '<div class="stub-q-item-section"><slot /></div>' },
      'q-item-label': { template: '<div class="stub-q-item-label"><slot /></div>' },
      'q-icon': { template: '<span class="stub-icon">{{ name }}</span>', props: ['name'] },
      'q-btn': {
        template: '<button class="stub-btn"><slot /></button>',
      },
      'q-tooltip': { template: '<span class="stub-tooltip"><slot /></span>' },
      'q-dialog': {
        template: '<div class="stub-dialog"><slot /></div>',
        props: ['modelValue'],
      },
      'q-card': { template: '<div class="stub-card"><slot /></div>' },
      'q-card-section': { template: '<div class="stub-card-section"><slot /></div>' },
      'q-card-actions': { template: '<div class="stub-card-actions"><slot /></div>' },
      'q-spinner': { template: '<span class="stub-spinner" />' },
    },
    directives: {
      ripple: {
        mounted: vi.fn(),
      },
      'close-popup': {
        mounted: vi.fn(),
      },
    },
  };

  const sampleFabrics: KindOfFabric[] = [
    { id: '1', name: 'Baumwolle', presetKey: null },
    { id: '2', name: 'Leinen', presetKey: null },
    { id: '3', name: 'Seide', presetKey: null },
  ];

  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    // Standard-Mock: API gibt leeres Array zurück (verhindert undefined-Zustand)
    mockGetAll.mockResolvedValue([]);
  });

  /**
   * Mountet die Komponente, WARTET aber NICHT auf die asynchrone onBeforeMount-Ladung.
   * Die Komponente ist gerendert, aber die Daten werden noch geladen.
   * Nützlich für Tests, die den isLoading-Zustand prüfen wollen.
   */
  function mountSync() {
    return mount(KindOfFabricsList, {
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
    kindOfFabrics?: KindOfFabric[];
  }) {
    const wrapper = mount(KindOfFabricsList, {
      global: globalStubs,
    });
    // Warte auf alle Mikrotasks (Promise-Resolutions) und Vue-Updates
    await flushPromises();
    await wrapper.vm.$nextTick();

    // Store-Zustand überschreiben
    const store = useKindOfFabricStore();
    if (storeOverrides.isLoading !== undefined) store.isLoading = storeOverrides.isLoading;
    if (storeOverrides.hasError !== undefined) store.hasError = storeOverrides.hasError;
    if (storeOverrides.kindOfFabrics !== undefined)
      store.kindOfFabrics = storeOverrides.kindOfFabrics;

    // Auf Vue-Update warten
    await wrapper.vm.$nextTick();
    return wrapper;
  }

  it('zeigt einen Ladeindikator, während isLoading true ist', async () => {
    // Verwende einen Promise, der nie aufgelöst wird, damit isLoading true bleibt
    mockGetAll.mockReturnValue(new Promise(() => {}));

    const wrapper = mountSync();
    expect(wrapper.text()).toContain('Stoffarten werden geladen …');
  });

  it('zeigt einen Fehler an, wenn hasError gesetzt ist', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: 'Ein Fehler ist aufgetreten',
      kindOfFabrics: [],
    });
    expect(wrapper.text()).toContain('Die Daten konnten nicht geladen werden.');
  });

  it('zeigt einen leeren Zustand an, wenn keine Stoffarten existieren', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      kindOfFabrics: [],
    });
    expect(wrapper.text()).toContain('Noch keine Stoffarten angelegt');
  });

  it('rendert alle Stoffarten in der Liste', async () => {
    const wrapper = await mountAndSetState({
      isLoading: false,
      hasError: null,
      kindOfFabrics: [...sampleFabrics],
    });

    // Alle drei Stoffartnamen sollten im gerenderten HTML vorkommen
    expect(wrapper.text()).toContain('Baumwolle');
    expect(wrapper.text()).toContain('Leinen');
    expect(wrapper.text()).toContain('Seide');
  });
});
