/**
 * Tests für die FabricsList-Komponente.
 *
 * Prüft die korrekte Darstellung der Fabric-Liste und das LoadingOverlay
 * während des initialen Ladens.
 *
 * @vitest-environment happy-dom
 */
import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import FabricsList from 'components/fabrics/FabricsList.vue';
import { useFabricStore } from 'src/stores/fabricStore';
import type { Fabric } from 'src/types/extendedFabric';

// Tauri-APIs mocken, da sie in der Testumgebung nicht verfügbar sind
vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((path: string) => `mock-${path}`),
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

// fabricApi mocken, damit loadFabrics sofort auflöst
vi.mock('src/api/fabric', () => ({
  fabricApi: {
    getAll: vi.fn(),
    save: vi.fn(),
    deleteFabric: vi.fn(),
  },
}));

import { fabricApi } from 'src/api/fabric';

// GenericInputs als Stub
vi.mock('components/generic/GenericInputs.vue', () => ({
  default: {
    name: 'GenericInputs',
    template: '<div class="generic-inputs-stub"><slot /></div>',
  },
}));

describe('FabricsList.vue', () => {
  /** Gemeinsame globale Stubs und Direktiven für alle Tests */
  const globalStubs = {
    stubs: {
      'q-card': {
        template: '<div :class="$attrs.class"><slot /></div>',
      },
      'q-card-section': { template: '<div><slot /></div>' },
      'q-img': { template: '<img class="stub-img" />' },
      'q-input': {
        template:
          '<div class="stub-input"><span class="stub-model">{{ modelValue }}</span><label>{{ label }}</label><slot name="append" /></div>',
        props: ['modelValue', 'label'],
      },
      'q-icon': { template: '<span class="stub-icon">{{ name }}</span>', props: ['name'] },
      'q-tooltip': { template: '<span class="stub-tooltip"><slot /></span>' },
      'q-dialog': { template: '<div class="stub-dialog"><slot /></div>' },
      'q-linear-progress': { template: '<div class="stub-linear-progress" />' },
      LoadingOverlay: {
        template:
          '<div class="loading-overlay-stub" :data-loading="loading" :data-label="label"><slot /></div>',
        props: ['loading', 'label', 'progress'],
      },
    },
    directives: {
      ripple: {
        mounted: vi.fn(),
      },
    },
  };

  const sampleFabric: Fabric = {
    id: 1,
    name: 'Test Fabric',
    length: 5.0,
    width: 1.5,
    costs: null,
    producer: 'TestProducer',
    kindOfFabricId: 1,
    dateOfPurchase: null,
    fotoPath: null,
    fileData: null,
    projects: [],
  };

  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    // Standard-Mock: getAll gibt leeres Array zurück
    vi.mocked(fabricApi.getAll).mockResolvedValue([]);
  });

  it('zeigt LoadingOverlay während des Ladens', async () => {
    const store = useFabricStore();
    store.isLoading = true;

    const wrapper = mount(FabricsList, {
      global: globalStubs,
    });

    // LoadingOverlay sollte sichtbar sein
    const overlay = wrapper.find('.loading-overlay-stub');
    expect(overlay.exists()).toBe(true);
    expect(overlay.attributes('data-label')).toBe('Fabrics werden geladen …');
  });

  it('zeigt kein LoadingOverlay nach dem Laden', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([]);

    const wrapper = mount(FabricsList, {
      global: globalStubs,
    });

    // Warten, bis die async-Operation in onBeforeMount abgeschlossen ist
    await flushPromises();

    // Das LoadingOverlay sollte nicht sichtbar sein (loading=false)
    const overlay = wrapper.find('.loading-overlay-stub');
    expect(overlay.attributes('data-loading')).toBe('false');
  });

  it('zeigt FabricCards wenn Fabrics geladen sind', async () => {
    // API so mocken, dass Fabrics geladen werden
    vi.mocked(fabricApi.getAll).mockResolvedValue([sampleFabric]);

    const wrapper = mount(FabricsList, {
      global: globalStubs,
    });

    // Warten auf async Lifecycle (onBeforeMount -> loadFabrics)
    await flushPromises();

    // Der Fabric-Producer und Length sollten im gerenderten HTML erscheinen
    expect(wrapper.html()).toContain('TestProducer');
    expect(wrapper.html()).toContain('>5<');
  });

  it('zeigt Hinweis wenn keine Fabrics vorhanden sind', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([]);

    const wrapper = mount(FabricsList, {
      global: globalStubs,
    });

    await flushPromises();

    expect(wrapper.text()).toContain('Keine Fabrics vorhanden');
  });

  it('zeigt keinen Hinweis während des Ladens', () => {
    const store = useFabricStore();
    store.isLoading = true;
    store.fabrics = [];

    const wrapper = mount(FabricsList, {
      global: globalStubs,
    });

    expect(wrapper.text()).not.toContain('Keine Fabrics vorhanden');
  });
});