/**
 * Tests fuer die FabricsList-Komponente.
 *
 * Prueft die korrekte Darstellung der Fabric-Liste, das LoadingOverlay
 * waehrend des initialen Ladens, den Leerzustand mit Icon und die
 * korrekte Darstellung der FabricCards.
 *
 * @vitest-environment happy-dom
 */
import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import FabricsList from 'components/fabrics/FabricsList.vue';
import { useFabricStore } from 'src/stores/fabricStore';
import { useSettingsStore } from 'src/stores/settingsStore';
import type { Fabric } from 'src/types/extendedFabric';

// Tauri-APIs mocken, da sie in der Testumgebung nicht verfuegbar sind
vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((path: string) => `mock-${path}`),
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

// fabricApi mocken, damit loadFabrics sofort aufloest
vi.mock('src/api/fabric', () => ({
  fabricApi: {
    getAll: vi.fn(),
    getHidden: vi.fn().mockResolvedValue([]),
    save: vi.fn(),
    deleteFabric: vi.fn(),
    restoreFabric: vi.fn(),
    purgeHiddenUnused: vi.fn().mockResolvedValue(0),
  },
}));

// The list now also loads kind-of-fabrics and fabric_x_project once.
vi.mock('src/api/kindOfFabric', () => ({
  kindOfFabricApi: {
    getAll: vi.fn().mockResolvedValue([]),
    save: vi.fn(),
    deleteKindOfFabric: vi.fn(),
  },
}));
vi.mock('src/api/fabricXProject', () => ({
  fabricXProjectApi: { getAll: vi.fn().mockResolvedValue([]), save: vi.fn() },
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
  /** Gemeinsame globale Stubs und Direktiven fuer alle Tests */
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
      'q-chip': {
        template: '<span class="stub-chip"><slot /></span>',
        props: ['color', 'text-color', 'icon', 'size'],
      },
      'q-btn': {
        template: '<button class="stub-btn"><slot /></button>',
        props: ['label', 'icon', 'color'],
      },
      'q-linear-progress': { template: '<div class="stub-linear-progress" />' },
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
    id: '1',
    name: 'Test Fabric',
    length: 5.0,
    width: 1.5,
    costs: null,
    totalCosts: null,
    hidden: false,
    producer: 'TestProducer',
    kindOfFabricId: '1',
    dateOfPurchase: null,
    fotoPath: null,
    newFotoPath: null,
    folderId: null,
    projects: [],
  };

  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    // Standard-Mock: getAll gibt leeres Array zurueck
    vi.mocked(fabricApi.getAll).mockResolvedValue([]);
    useSettingsStore().fabricView = 'grid';
  });

  it('zeigt LoadingOverlay waehrend des Ladens', async () => {
    const store = useFabricStore();
    store.isLoading = true;

    const wrapper = mount(FabricsList, {
      global: globalStubs,
    });

    // LoadingOverlay sollte sichtbar sein
    const overlay = wrapper.find('.loading-overlay-stub');
    expect(overlay.exists()).toBe(true);
    expect(overlay.attributes('data-label')).toBe('Stoffe werden geladen …');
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

    // Der Fabric-Producer, Length und Name sollten im gerenderten HTML erscheinen
    expect(wrapper.html()).toContain('TestProducer');
    expect(wrapper.html()).toContain('>5.0<');
    expect(wrapper.html()).toContain('Test Fabric');
  });

  it('zeigt Empty-State mit Icon wenn keine Fabrics vorhanden sind', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([]);

    const wrapper = mount(FabricsList, {
      global: globalStubs,
    });

    await flushPromises();

    // Der leere Zustand sollte das Icon und den Hinweis enthalten
    expect(wrapper.text()).toContain('Noch keine Stoffe angelegt');
    expect(wrapper.text()).toContain('Tippe auf „+“');
    expect(wrapper.html()).toContain('inventory_2');
  });

  it('zeigt keinen Hinweis waehrend des Ladens', () => {
    const store = useFabricStore();
    store.isLoading = true;
    store.fabrics = [];

    const wrapper = mount(FabricsList, {
      global: globalStubs,
    });

    expect(wrapper.text()).not.toContain('Noch keine Stoffe angelegt');
  });

  it('zeigt vorhandene Fabrics weiter an, während isLoading=true (kein Overlay)', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([sampleFabric]);

    const wrapper = mount(FabricsList, {
      global: globalStubs,
    });

    // isLoading auf true setzen, obwohl Daten bereits vorhanden sind
    const store = useFabricStore();
    store.isLoading = true;
    store.fabrics = [sampleFabric];
    await wrapper.vm.$nextTick();

    // Daten bleiben sichtbar; kein Lade-Overlay (nur beim ersten, leeren Laden)
    expect(wrapper.text()).toContain('Test Fabric');
    expect(wrapper.text()).not.toContain('Stoffe werden geladen …');
  });

  // ─── Master-Detail: Aktivierung und Auswahl ─────────────────

  it('leitet activate mit der Fabric-ID weiter', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([sampleFabric]);

    const wrapper = mount(FabricsList, { global: globalStubs });
    await flushPromises();

    await wrapper.find('.fabric-card').trigger('click');

    expect(wrapper.emitted('activate')?.[0]).toEqual(['1']);
  });

  it('markiert die ausgewaehlte Karte ueber selectedId', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([sampleFabric]);

    const wrapper = mount(FabricsList, { props: { selectedId: '1' }, global: globalStubs });
    await flushPromises();

    expect(wrapper.find('.selected-card').exists()).toBe(true);
  });

  it('nutzt ohne Split-View das urspruengliche Raster', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([sampleFabric]);

    const wrapper = mount(FabricsList, { global: globalStubs });
    await flushPromises();

    expect(wrapper.find('.col-md-4').exists()).toBe(true);
  });

  it('schaltet im Split-View auf col-12 col-lg-6', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([sampleFabric]);

    const wrapper = mount(FabricsList, { props: { splitView: true }, global: globalStubs });
    await flushPromises();

    expect(wrapper.find('.col-12.col-lg-6').exists()).toBe(true);
  });

  // ─── Ansicht-Umschalter: Raster ↔ Liste ─────────────────────

  it('zeigt standardmaessig das Raster', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([sampleFabric]);

    const wrapper = mount(FabricsList, { global: globalStubs });
    await flushPromises();

    expect(wrapper.find('.col-md-4').exists()).toBe(true);
    expect(wrapper.find('.stub-list').exists()).toBe(false);
  });

  it('schaltet ueber den Umschalter auf die kompakte Liste um', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([sampleFabric]);

    const wrapper = mount(FabricsList, { global: globalStubs });
    await flushPromises();

    wrapper.findComponent({ name: 'QBtnToggle' }).vm.$emit('update:modelValue', 'list');
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-list').exists()).toBe(true);
    expect(wrapper.find('.col-md-4').exists()).toBe(false);
    expect(useSettingsStore().fabricView).toBe('list');
  });

  it('leitet activate aus der Listenzeile weiter', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([sampleFabric]);

    const wrapper = mount(FabricsList, { global: globalStubs });
    await flushPromises();

    wrapper.findComponent({ name: 'QBtnToggle' }).vm.$emit('update:modelValue', 'list');
    await wrapper.vm.$nextTick();

    await wrapper.find('.stub-item').trigger('click');

    expect(wrapper.emitted('activate')?.[0]).toEqual(['1']);
  });

  it('markiert die ausgewaehlte Listenzeile ueber selectedId', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([sampleFabric]);

    const wrapper = mount(FabricsList, { props: { selectedId: '1' }, global: globalStubs });
    await flushPromises();

    wrapper.findComponent({ name: 'QBtnToggle' }).vm.$emit('update:modelValue', 'list');
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-item.selected-card').exists()).toBe(true);
  });

  // ─── Fokus-Navigation: ↑/↓ ──────────────────────────────────

  it('verschiebt den Fokus mit Pfeil runter/hoch', async () => {
    vi.mocked(fabricApi.getAll).mockResolvedValue([
      sampleFabric,
      { ...sampleFabric, id: '2', name: 'Second Fabric' },
    ]);

    const wrapper = mount(FabricsList, { global: globalStubs, attachTo: document.body });
    await flushPromises();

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
