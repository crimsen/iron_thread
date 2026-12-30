/**
 * Tests für die PatternPage.
 *
 * Prüft das Master-Detail-Verhalten: unter md öffnet ein Kartenklick die
 * Übersicht als Dialog, ab md wählt er aus (Panel rechts). Ausserdem den
 * Anlege-Dialog über den FAB.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import PatternPage from 'src/pages/PatternPage.vue';
import { usePatternStore } from 'src/stores/patternStore';
import type { Pattern } from 'src/types/extendedPattern';

// Quasar-Breakpoint steuerbar machen (kein Quasar-Plugin in Vitest installiert).
const { mockScreen } = vi.hoisted(() => ({ mockScreen: { lt: { md: false } } }));

vi.mock('quasar', () => ({
  useQuasar: () => ({ screen: mockScreen }),
  Notify: { create: vi.fn() },
}));

vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((path: string) => `mock-${path}`),
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

vi.mock('src/api/pattern', () => ({
  patternApi: {
    getAll: vi.fn().mockResolvedValue([]),
    save: vi.fn(),
    deletePattern: vi.fn(),
  },
}));

// PatternsList als Stub mit activate-Button.
vi.mock('src/components/patterns/PatternsList.vue', () => ({
  default: {
    name: 'PatternsList',
    props: ['selectedId', 'splitView'],
    emits: ['activate'],
    template:
      '<div class="patterns-list-stub"><button class="activate-btn" @click="$emit(\'activate\', \'1\')">PatternsList</button></div>',
  },
}));

// GenericInputs als Stub mit den nötigen Events und sichtbarem Namen.
vi.mock('src/components/generic/GenericInputs.vue', () => ({
  default: {
    name: 'GenericInputs',
    props: ['modelValue', 'readonly', 'title'],
    emits: ['edit', 'save', 'cancel', 'delete'],
    template:
      '<div class="generic-inputs-stub" :data-readonly="readonly"><span class="gi-name">{{ modelValue?.name }}</span></div>',
  },
}));

import { patternApi } from 'src/api/pattern';

describe('PatternPage.vue', () => {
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

  it('rendert die Liste und den FAB', () => {
    const wrapper = mount(PatternPage, { global: globalStubs });
    expect(wrapper.find('.patterns-list-stub').exists()).toBe(true);
    expect(wrapper.find('.stub-btn').exists()).toBe(true);
  });

  it('öffnet den Anlege-Dialog über den FAB', async () => {
    const wrapper = mount(PatternPage, { global: globalStubs });
    expect(wrapper.find('.stub-dialog').exists()).toBe(false);

    await wrapper.find('.stub-btn').trigger('click');
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-dialog').exists()).toBe(true);
  });

  // ─── Unter md: Kartenklick öffnet den Dialog ────────────────

  it('unter md: Kartenklick öffnet die Übersicht, Bearbeiten wechselt, Abbrechen schließt ohne Store-Mutation', async () => {
    mockScreen.lt.md = true;
    const store = usePatternStore();
    store.patterns = [{ ...samplePattern }];

    const wrapper = mount(PatternPage, { global: globalStubs });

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
    expect(store.patterns[0]!.name).toBe('Test Pattern');
  });

  // ─── Ab md: Auswahl + Panel ─────────────────────────────────

  it('ab md: Kartenklick wählt aus (kein Dialog) und das Panel zeigt den Datensatz', async () => {
    mockScreen.lt.md = false;
    const store = usePatternStore();
    store.patterns = [{ ...samplePattern }];

    const wrapper = mount(PatternPage, { global: globalStubs });

    await wrapper.find('.activate-btn').trigger('click');
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.detail-panel').exists()).toBe(true);
    expect(wrapper.find('.stub-dialog').exists()).toBe(false);
    expect(wrapper.find('.detail-panel .gi-name').text()).toBe('Test Pattern');
  });

  it('ab md: Bearbeiten öffnet den Dialog, ein Store-Update erscheint im Panel', async () => {
    mockScreen.lt.md = false;
    const store = usePatternStore();
    store.patterns = [{ ...samplePattern }];
    vi.mocked(patternApi.save).mockImplementation(async (p) => p as Pattern);

    const wrapper = mount(PatternPage, { global: globalStubs });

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
        ...store.patterns[0],
        name: 'Updated',
      });
    await flushPromises();

    expect(wrapper.find('.detail-panel .gi-name').text()).toBe('Updated');
  });

  // ─── Tastatur-Shortcuts ─────────────────────────────────────

  it('öffnet den Anlege-Dialog mit Ctrl+N', async () => {
    const wrapper = mount(PatternPage, { global: globalStubs });

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'n', ctrlKey: true }));
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-dialog').exists()).toBe(true);
  });

  it('hebt die Auswahl mit Escape auf (kein Dialog offen)', async () => {
    mockScreen.lt.md = false;
    const store = usePatternStore();
    store.patterns = [{ ...samplePattern }];

    const wrapper = mount(PatternPage, { global: globalStubs });
    await wrapper.find('.activate-btn').trigger('click');
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.detail-panel').exists()).toBe(true);

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.detail-panel').exists()).toBe(false);
  });
});
