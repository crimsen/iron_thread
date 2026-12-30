/**
 * Tests für die FabricPage-Komponente.
 *
 * Prüft das Master-Detail-Verhalten: unter md öffnet ein Kartenklick die
 * Übersicht als Dialog, ab md wählt er aus (Panel rechts). Ausserdem den
 * Anlege-Dialog über den FAB und das LoadingOverlay.
 *
 * @vitest-environment happy-dom
 */
import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import FabricPage from 'src/pages/FabricPage.vue';
import { useFabricStore } from 'src/stores/fabricStore';
import type { Fabric } from 'src/types/extendedFabric';

// Quasar-Breakpoint steuerbar machen (kein Quasar-Plugin in Vitest installiert).
const { mockScreen } = vi.hoisted(() => ({ mockScreen: { lt: { md: false } } }));

vi.mock('quasar', () => ({
  useQuasar: () => ({ screen: mockScreen }),
  Notify: { create: vi.fn() },
}));

// Tauri-APIs mocken, da sie in der Testumgebung nicht verfügbar sind
vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((path: string) => `mock-${path}`),
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

vi.mock('src/api/fabric', () => ({
  fabricApi: {
    getAll: vi.fn().mockResolvedValue([]),
    getHidden: vi.fn().mockResolvedValue([]),
    save: vi.fn(),
    deleteFabric: vi.fn(),
    restoreFabric: vi.fn(),
    purgeHiddenUnused: vi.fn().mockResolvedValue(0),
  },
}));

// GenericInputs als Stub mit den nötigen Events und sichtbarem Namen.
vi.mock('components/generic/GenericInputs.vue', () => ({
  default: {
    name: 'GenericInputs',
    props: ['modelValue', 'readonly'],
    emits: ['edit', 'save', 'cancel', 'delete'],
    template:
      '<div class="generic-inputs-stub" :data-readonly="readonly"><span class="gi-name">{{ modelValue?.name }}</span></div>',
  },
}));

import { fabricApi } from 'src/api/fabric';

describe('FabricPage.vue', () => {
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

  /** Gemeinsame globale Stubs und Direktiven für alle Tests */
  const globalStubs = {
    stubs: {
      'q-page': { template: '<div class="q-page"><slot /></div>' },
      'q-dialog': {
        props: ['modelValue'],
        template: '<div v-if="modelValue" class="stub-dialog"><slot /></div>',
      },
      'q-page-sticky': { template: '<div class="stub-page-sticky"><slot /></div>' },
      'q-btn': {
        template: '<button class="stub-btn"><slot /></button>',
      },
      'q-tooltip': { template: '<span class="stub-tooltip"><slot /></span>' },
      LoadingOverlay: {
        template:
          '<div class="loading-overlay-stub" :data-loading="loading" :data-label="label"><slot /></div>',
        props: ['loading', 'label', 'progress'],
      },
      FabricsList: {
        name: 'FabricsList',
        props: ['selectedId', 'splitView'],
        emits: ['activate'],
        template:
          '<div class="fabrics-list-stub"><button class="activate-btn" @click="$emit(\'activate\', \'1\')">FabricsList</button></div>',
      },
    },
    directives: {
      ripple: {
        mounted: vi.fn(),
      },
    },
  };

  beforeEach(() => {
    mockScreen.lt.md = false;
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  // ─── Grundgerüst ────────────────────────────────────────────

  it('enthält ein LoadingOverlay-Element', () => {
    const wrapper = mount(FabricPage, { global: globalStubs });

    const overlay = wrapper.find('.loading-overlay-stub');
    expect(overlay.exists()).toBe(true);
    expect(overlay.attributes('data-label')).toBe('Wird gespeichert …');
  });

  it('zeigt LoadingOverlay standardmäßig nicht (loading=false)', () => {
    const wrapper = mount(FabricPage, { global: globalStubs });

    const overlay = wrapper.find('.loading-overlay-stub');
    expect(overlay.attributes('data-loading')).toBe('false');
  });

  it('zeigt FabricsList-Komponente', () => {
    const wrapper = mount(FabricPage, { global: globalStubs });

    expect(wrapper.text()).toContain('FabricsList');
  });

  it('zeigt Add-Button an', () => {
    const wrapper = mount(FabricPage, { global: globalStubs });

    const buttons = wrapper.findAll('.stub-btn');
    expect(buttons.length).toBeGreaterThanOrEqual(1);
  });

  it('öffnet den Anlege-Dialog über den FAB', async () => {
    const wrapper = mount(FabricPage, { global: globalStubs });
    expect(wrapper.find('.stub-dialog').exists()).toBe(false);

    await wrapper.find('.stub-btn').trigger('click');
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-dialog').exists()).toBe(true);
  });

  // ─── Unter md: Kartenklick öffnet den Dialog ────────────────

  it('unter md: Kartenklick öffnet die Übersicht, Bearbeiten wechselt, Abbrechen schließt ohne Store-Mutation', async () => {
    mockScreen.lt.md = true;
    const store = useFabricStore();
    store.fabrics = [{ ...sampleFabric }];

    const wrapper = mount(FabricPage, { global: globalStubs });

    await wrapper.find('.activate-btn').trigger('click');
    await wrapper.vm.$nextTick();

    // Kein Panel, Dialog in der schreibgeschützten Übersicht
    expect(wrapper.find('.detail-panel').exists()).toBe(false);
    const dialogInputs = wrapper.find('.stub-dialog').findComponent({ name: 'GenericInputs' });
    expect(dialogInputs.attributes('data-readonly')).toBe('true');

    // „Bearbeiten“ wechselt in den Editier-Modus
    dialogInputs.vm.$emit('edit');
    await wrapper.vm.$nextTick();
    expect(
      wrapper
        .find('.stub-dialog')
        .findComponent({ name: 'GenericInputs' })
        .attributes('data-readonly'),
    ).toBe('false');

    // „Abbrechen“ schließt den Dialog
    wrapper.find('.stub-dialog').findComponent({ name: 'GenericInputs' }).vm.$emit('cancel');
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.stub-dialog').exists()).toBe(false);

    // Keine Store-Mutation
    expect(store.fabrics[0]!.name).toBe('Test Fabric');
  });

  // ─── Ab md: Auswahl + Panel ─────────────────────────────────

  it('ab md: Kartenklick wählt aus (kein Dialog) und das Panel zeigt den Datensatz', async () => {
    mockScreen.lt.md = false;
    const store = useFabricStore();
    store.fabrics = [{ ...sampleFabric }];

    const wrapper = mount(FabricPage, { global: globalStubs });

    await wrapper.find('.activate-btn').trigger('click');
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.detail-panel').exists()).toBe(true);
    expect(wrapper.find('.stub-dialog').exists()).toBe(false);
    expect(wrapper.find('.detail-panel .gi-name').text()).toBe('Test Fabric');
  });

  it('ab md: Bearbeiten öffnet den Dialog, ein Store-Update erscheint im Panel', async () => {
    mockScreen.lt.md = false;
    const store = useFabricStore();
    store.fabrics = [{ ...sampleFabric }];
    vi.mocked(fabricApi.save).mockImplementation(async (f) => f as Fabric);

    const wrapper = mount(FabricPage, { global: globalStubs });

    await wrapper.find('.activate-btn').trigger('click');
    await wrapper.vm.$nextTick();

    // Panel-„Bearbeiten“ öffnet den Dialog
    wrapper.find('.detail-panel').findComponent({ name: 'GenericInputs' }).vm.$emit('edit');
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.stub-dialog').exists()).toBe(true);

    // Speichern aktualisiert den Store; das Panel zeigt die neue Version
    wrapper
      .find('.stub-dialog')
      .findComponent({ name: 'GenericInputs' })
      .vm.$emit('save', {
        ...store.fabrics[0],
        name: 'Updated',
      });
    await flushPromises();

    expect(wrapper.find('.detail-panel .gi-name').text()).toBe('Updated');
  });

  // ─── Tastatur-Shortcuts ─────────────────────────────────────

  it('öffnet den Anlege-Dialog mit Ctrl+N', async () => {
    const wrapper = mount(FabricPage, { global: globalStubs });

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'n', ctrlKey: true }));
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-dialog').exists()).toBe(true);
  });

  it('hebt die Auswahl mit Escape auf (kein Dialog offen)', async () => {
    mockScreen.lt.md = false;
    const store = useFabricStore();
    store.fabrics = [{ ...sampleFabric }];

    const wrapper = mount(FabricPage, { global: globalStubs });
    await wrapper.find('.activate-btn').trigger('click');
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.detail-panel').exists()).toBe(true);

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.detail-panel').exists()).toBe(false);
  });
});
