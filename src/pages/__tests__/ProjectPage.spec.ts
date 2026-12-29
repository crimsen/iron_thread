/**
 * Tests für die ProjectPage.
 *
 * Prüft das Master-Detail-Verhalten: unter md öffnet ein Kartenklick die
 * Übersicht als Dialog, ab md wählt er aus (Panel rechts). Ausserdem den
 * Anlege-Dialog über den FAB und die Löschbestätigung (liegt jetzt hier).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import ProjectPage from 'src/pages/ProjectPage.vue';
import { useProjectStore } from 'src/stores/projectStore';
import type { Project } from 'src/types/extendenProject';

// Quasar-Breakpoint steuerbar machen (kein Quasar-Plugin in Vitest installiert).
const { mockScreen } = vi.hoisted(() => ({ mockScreen: { lt: { md: false } } }));

vi.mock('quasar', () => ({
  useQuasar: () => ({ screen: mockScreen }),
  Notify: { create: vi.fn() },
}));

vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((path: string) => `mock-${path}`),
  invoke: vi.fn(),
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

const { mockGetAll, mockSave, mockDelete } = vi.hoisted(() => ({
  mockGetAll: vi.fn().mockResolvedValue([] as Project[]),
  mockSave: vi.fn(),
  mockDelete: vi.fn().mockResolvedValue(undefined),
}));

vi.mock('src/api/project', () => ({
  projectApi: {
    getAll: mockGetAll,
    save: mockSave,
    deleteProject: mockDelete,
  },
}));

vi.mock('src/api/fabricXProject', () => ({
  fabricXProjectApi: { getAll: vi.fn().mockResolvedValue([]), save: vi.fn() },
}));

// ProjectsList als Stub mit activate-Button.
vi.mock('src/components/projects/ProjectsList.vue', () => ({
  default: {
    name: 'ProjectsList',
    props: ['selectedId', 'splitView'],
    emits: ['activate'],
    template:
      '<div class="projects-list-stub"><button class="activate-btn" @click="$emit(\'activate\', \'1\')">ProjectsList</button></div>',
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

describe('ProjectPage.vue', () => {
  const sampleProject: Project = {
    id: '1',
    personId: null,
    folderId: null,
    name: 'Test Projekt',
    size: 15,
    fabrics: [],
    patterns: [],
    fotoPaths: [],
    newFotoPaths: [],
    totalCosts: 25.0,
    fabricCosts: [],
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
        template: '<button class="stub-btn">{{ label }}</button>',
        props: ['label', 'color', 'flat'],
      },
      'q-card': { template: '<div class="stub-card"><slot /></div>' },
      'q-card-section': { template: '<div class="stub-section"><slot /></div>' },
      'q-card-actions': { template: '<div class="stub-card-actions"><slot /></div>' },
      'q-icon': {
        template: '<span class="stub-icon"><slot /></span>',
        props: ['name', 'color', 'size'],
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

  beforeEach(() => {
    mockScreen.lt.md = false;
    setActivePinia(createPinia());
    vi.clearAllMocks();
    mockGetAll.mockResolvedValue([]);
    mockDelete.mockResolvedValue(undefined);
  });

  // ─── Grundgerüst ────────────────────────────────────────────

  it('rendert die Liste und den FAB', () => {
    const wrapper = mount(ProjectPage, { global: globalStubs });
    expect(wrapper.find('.projects-list-stub').exists()).toBe(true);
    expect(wrapper.find('.stub-btn').exists()).toBe(true);
  });

  it('öffnet den Anlege-Dialog über den FAB', async () => {
    const wrapper = mount(ProjectPage, { global: globalStubs });
    expect(wrapper.find('.stub-dialog').exists()).toBe(false);

    await wrapper.find('.stub-btn').trigger('click');
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-dialog').exists()).toBe(true);
  });

  // ─── Unter md: Kartenklick öffnet den Dialog ────────────────

  it('unter md: Kartenklick öffnet die Übersicht, Bearbeiten wechselt, Abbrechen schließt ohne Store-Mutation', async () => {
    mockScreen.lt.md = true;
    const store = useProjectStore();
    store.projects = [{ ...sampleProject }];

    const wrapper = mount(ProjectPage, { global: globalStubs });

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
    expect(store.projects[0]!.name).toBe('Test Projekt');
  });

  // ─── Ab md: Auswahl + Panel ─────────────────────────────────

  it('ab md: Kartenklick wählt aus (kein Dialog) und das Panel zeigt den Datensatz', async () => {
    mockScreen.lt.md = false;
    const store = useProjectStore();
    store.projects = [{ ...sampleProject }];

    const wrapper = mount(ProjectPage, { global: globalStubs });

    await wrapper.find('.activate-btn').trigger('click');
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.detail-panel').exists()).toBe(true);
    expect(wrapper.find('.stub-dialog').exists()).toBe(false);
    expect(wrapper.find('.detail-panel .gi-name').text()).toBe('Test Projekt');
  });

  it('ab md: Bearbeiten öffnet den Dialog, ein Store-Update erscheint im Panel', async () => {
    mockScreen.lt.md = false;
    const store = useProjectStore();
    store.projects = [{ ...sampleProject }];
    mockSave.mockImplementation(async (p: Project) => p);

    const wrapper = mount(ProjectPage, { global: globalStubs });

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
        ...store.projects[0],
        name: 'Updated',
      });
    await flushPromises();

    expect(wrapper.find('.detail-panel .gi-name').text()).toBe('Updated');
  });

  // ─── Löschbestätigung ───────────────────────────────────────

  /** Aktiviert das Projekt (ab md), öffnet den Dialog und stößt das Löschen an. */
  async function openDeleteConfirm() {
    mockScreen.lt.md = false;
    const store = useProjectStore();
    store.projects = [{ ...sampleProject }];
    const wrapper = mount(ProjectPage, { global: globalStubs });

    await wrapper.find('.activate-btn').trigger('click');
    await wrapper.vm.$nextTick();
    wrapper.find('.detail-panel').findComponent({ name: 'GenericInputs' }).vm.$emit('edit');
    await wrapper.vm.$nextTick();
    wrapper.find('.stub-dialog').findComponent({ name: 'GenericInputs' }).vm.$emit('delete');
    await wrapper.vm.$nextTick();
    return wrapper;
  }

  it('öffnet den Bestätigungsdialog bei Klick auf Delete', async () => {
    const wrapper = await openDeleteConfirm();
    expect(wrapper.text()).toContain('Projekt wirklich löschen?');
    expect(wrapper.text()).toContain('Test Projekt');
  });

  it('schließt den Bestätigungsdialog bei Abbrechen', async () => {
    const wrapper = await openDeleteConfirm();
    expect(wrapper.text()).toContain('Projekt wirklich löschen?');

    const cancelBtn = wrapper.findAll('.stub-btn').find((btn) => btn.text().includes('Abbrechen'));
    expect(cancelBtn).toBeDefined();
    await cancelBtn!.trigger('click');
    await wrapper.vm.$nextTick();

    expect(wrapper.text()).not.toContain('Projekt wirklich löschen?');
  });

  it('ruft deleteProject im Store bei Bestätigung auf', async () => {
    const wrapper = await openDeleteConfirm();

    const deleteBtn = wrapper.findAll('.stub-btn').find((btn) => btn.text().includes('Löschen'));
    expect(deleteBtn).toBeDefined();
    await deleteBtn!.trigger('click');
    await flushPromises();
    await wrapper.vm.$nextTick();

    expect(mockDelete).toHaveBeenCalledWith(sampleProject);
    expect(wrapper.text()).not.toContain('Projekt wirklich löschen?');
  });

  it('zeigt LoadingOverlay während des Löschvorgangs', async () => {
    mockDelete.mockReturnValue(new Promise(() => {}));
    const wrapper = await openDeleteConfirm();

    const deleteBtn = wrapper.findAll('.stub-btn').find((btn) => btn.text().includes('Löschen'));
    await deleteBtn!.trigger('click');
    await wrapper.vm.$nextTick();

    const overlay = wrapper.find('.loading-overlay-stub');
    expect(overlay.attributes('data-loading')).toBe('true');
    expect(overlay.attributes('data-label')).toBe('Wird gelöscht …');
  });

  // ─── Tastatur-Shortcuts ─────────────────────────────────────

  it('öffnet den Anlege-Dialog mit Ctrl+N', async () => {
    const wrapper = mount(ProjectPage, { global: globalStubs });

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'n', ctrlKey: true }));
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.stub-dialog').exists()).toBe(true);
  });

  it('hebt die Auswahl mit Escape auf (kein Dialog offen)', async () => {
    mockScreen.lt.md = false;
    const store = useProjectStore();
    store.projects = [{ ...sampleProject }];

    const wrapper = mount(ProjectPage, { global: globalStubs });
    await wrapper.find('.activate-btn').trigger('click');
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.detail-panel').exists()).toBe(true);

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.detail-panel').exists()).toBe(false);
  });
});
