import { beforeEach, describe, expect, it, vi } from 'vitest';
import { flushPromises, mount } from '@vue/test-utils';
import {
  createMemoryHistory,
  createRouter,
  isNavigationFailure,
  NavigationFailureType,
} from 'vue-router';
import { addOpenedFiles, clearOpenedFiles, openedFilesState } from 'src/stores/openedFilesStore';
import { applySettings } from 'src/stores/settingsStore';
import KnowledgePage from '../KnowledgePage.vue';

const mocks = vi.hoisted(() => ({ exists: vi.fn() }));
vi.mock('quasar', () => ({
  useQuasar: () => ({ screen: { lt: { md: false } } }),
  Notify: { create: vi.fn() },
}));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
  convertFileSrc: (path: string) => path,
}));
vi.mock('@tauri-apps/plugin-fs', () => ({ exists: mocks.exists }));
vi.mock('src/utils/nativeDesktop', () => ({ isNativeDesktop: () => true }));
vi.mock('src/stores/knowledgeStore', () => ({
  useKnowledgeStore: () => ({
    loadKnowledge: vi.fn(),
    loaded: true,
    entries: [
      {
        id: 'k1',
        name: 'Säume',
        notes: null,
        folderId: null,
        files: [
          {
            id: 'file',
            path: '/app/knowledge/file.pdf',
            previewPath: null,
            displayName: 'Anleitung.pdf',
          },
        ],
      },
      {
        id: 'k2',
        name: 'Zwickel',
        notes: null,
        folderId: 'f2',
        files: [],
      },
    ],
  }),
}));

const slot = { template: '<div><slot /></div>' };
const stubs = {
  'q-page': slot,
  'q-page-sticky': slot,
  'q-card': slot,
  'q-card-section': slot,
  'q-card-actions': slot,
  'q-list': slot,
  'q-item': slot,
  'q-item-section': slot,
  'q-item-label': slot,
  'q-icon': true,
  'q-btn': { props: ['label'], template: '<button>{{ label }}<slot /></button>' },
  'q-tooltip': true,
  'q-img': true,
  'q-menu': { template: '<div />' },
  'q-dialog': {
    props: ['modelValue'],
    template: '<div v-if="modelValue" class="q-dialog"><slot /></div>',
  },
  'q-form': { template: '<form><slot /></form>' },
  'q-input': {
    props: ['label', 'modelValue'],
    template:
      '<input :aria-label="label" :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
  },
  'q-file': true,
  'q-option-group': true,
  'q-expansion-item': true,
  'q-editor': true,
  ListToolbar: true,
  FolderPath: true,
  FolderNavigation: true,
  FolderMoveAction: true,
};

async function openKnowledge() {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/knowledge', component: KnowledgePage },
      {
        path: '/patterns',
        name: 'patterns',
        component: { template: '<main>Schnittmuster</main>' },
      },
    ],
  });
  await router.push('/knowledge');
  const wrapper = mount(
    { template: '<router-view />' },
    {
      attachTo: document.body,
      global: { plugins: [router], stubs, directives: { ClosePopup: {} } },
    },
  );
  await flushPromises();
  return { router, wrapper };
}

beforeEach(() => {
  clearOpenedFiles();
  mocks.exists.mockResolvedValue(true);
});

describe('KnowledgePage overlay and navigation behavior', () => {
  it('lets top overlays claim Escape and prevents new drafts behind menus', async () => {
    const { wrapper } = await openKnowledge();
    await wrapper.get('[data-focusable-card]').trigger('click');
    await wrapper.get('button[aria-label="Vorschau für „Anleitung.pdf“"]').trigger('click');
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    await flushPromises();
    expect(wrapper.find('.detail-panel').exists()).toBe(true);
    await wrapper.get('.knowledge-preview button[aria-label="Schließen"]').trigger('click');
    const menu = document.createElement('div');
    menu.className = 'q-menu';
    document.body.append(menu);
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'n', ctrlKey: true }));
    await flushPromises();
    expect(wrapper.find('input[aria-label="Titel"]').exists()).toBe(false);
    menu.remove();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    await flushPromises();
    expect(wrapper.find('.detail-panel').exists()).toBe(false);
    wrapper.unmount();
  });

  it('keeps the draft and OS queue when rejecting navigation, then leaves on explicit discard', async () => {
    const { router, wrapper } = await openKnowledge();
    await wrapper.get('button[aria-label="Neuer Wissenseintrag"]').trigger('click');
    await wrapper.get('input[aria-label="Titel"]').setValue('Ungespeichert');
    const pdf = { path: '/app/patterns/handoff.pdf', name: 'Handoff.pdf' };
    addOpenedFiles([pdf]);

    const first = router.push({ name: 'patterns' });
    await flushPromises();
    const keep = wrapper.findAll('button').find((button) => button.text() === 'Weiter bearbeiten')!;
    await keep.trigger('click');
    expect(isNavigationFailure(await first, NavigationFailureType.aborted)).toBe(true);
    expect(wrapper.get<HTMLInputElement>('input[aria-label="Titel"]').element.value).toBe(
      'Ungespeichert',
    );
    expect(openedFilesState.pending).toEqual([pdf]);

    const second = router.push({ name: 'patterns' });
    await flushPromises();
    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Verwerfen')!
      .trigger('click');
    await second;
    await flushPromises();
    expect(router.currentRoute.value.name).toBe('patterns');
    expect(wrapper.find('input[aria-label="Titel"]').exists()).toBe(false);
    expect(openedFilesState.pending).toEqual([pdf]);
    wrapper.unmount();
  });
});

describe('KnowledgePage folder filtering', () => {
  it('shows only unfiled entries at the root and a folder’s entries when selected', async () => {
    applySettings({ foldersEnabled: true });
    const folderNav = {
      name: 'FolderNavigation',
      props: ['modelValue'],
      emits: ['update:modelValue'],
      template: '<div class="folder-nav-stub" />',
    };
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [{ path: '/knowledge', component: KnowledgePage }],
    });
    await router.push('/knowledge');
    const wrapper = mount(
      { template: '<router-view />' },
      {
        attachTo: document.body,
        global: {
          plugins: [router],
          stubs: { ...stubs, FolderNavigation: folderNav },
          directives: { ClosePopup: {} },
        },
      },
    );
    await flushPromises();
    expect(wrapper.text()).toContain('Säume');
    expect(wrapper.text()).not.toContain('Zwickel');

    wrapper.findComponent(folderNav).vm.$emit('update:modelValue', 'f2');
    await flushPromises();
    expect(wrapper.text()).toContain('Zwickel');
    expect(wrapper.text()).not.toContain('Säume');

    wrapper.unmount();
    applySettings({ foldersEnabled: false });
  });
});
