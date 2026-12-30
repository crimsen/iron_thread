import { beforeEach, describe, expect, it, vi } from 'vitest';
import { flushPromises, mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { folderApi } from 'src/api/folder';
import { useFolderStore } from 'src/stores/folderStore';
import FolderNavigation from '../FolderNavigation.vue';

vi.mock('src/api/folder', () => ({ folderApi: { getFolders: vi.fn(), deleteFolder: vi.fn() } }));
const root = { id: 'root', name: 'Techniken', scope: 'knowledge', parentId: null };
const leaf = { id: 'leaf', name: 'Säume', scope: 'knowledge', parentId: root.id };
const slot = { template: '<div><slot /></div>' };
const stubs = {
  'q-btn': { props: ['label'], template: '<button>{{ label }}<slot /></button>' },
  'q-menu': slot,
  'q-list': slot,
  'q-item': slot,
  'q-item-section': slot,
  'q-icon': true,
  'q-dialog': { template: '<div />' },
  'q-input': true,
  'q-card': slot,
  'q-card-section': slot,
  'q-card-actions': slot,
};

async function selectedLeaf() {
  const store = useFolderStore();
  await store.loadFolders('knowledge', true);
  const wrapper = mount(FolderNavigation, {
    props: { scope: 'knowledge', enabled: true, modelValue: leaf.id },
    global: {
      mocks: { $q: { screen: { gt: { sm: true }, lt: { md: false } } } },
      stubs,
      directives: { ClosePopup: {} },
    },
  });
  await flushPromises();
  return { wrapper, store };
}

beforeEach(() => {
  vi.resetAllMocks();
  setActivePinia(createPinia());
  vi.mocked(folderApi.getFolders).mockResolvedValue([{ ...root }, { ...leaf }]);
});

describe('FolderNavigation selection after reload', () => {
  it('selects the surviving parent after local deletion and a complete reload', async () => {
    const { wrapper, store } = await selectedLeaf();
    vi.mocked(folderApi.getFolders).mockResolvedValueOnce([root]);
    await store.deleteFolder('knowledge', leaf.id);
    await flushPromises();
    expect(wrapper.emitted('update:modelValue')).toEqual([[root.id]]);
    wrapper.unmount();
  });

  it('keeps selection during a failed reload and a move, then falls back to root after peer deletion', async () => {
    const { wrapper, store } = await selectedLeaf();
    vi.mocked(folderApi.getFolders).mockRejectedValueOnce(new Error('offline'));
    await expect(store.loadFolders('knowledge', true)).rejects.toThrow('offline');
    expect(wrapper.emitted('update:modelValue')).toBeUndefined();
    vi.mocked(folderApi.getFolders).mockResolvedValueOnce([root, { ...leaf, parentId: null }]);
    await store.loadFolders('knowledge', true);
    await flushPromises();
    expect(wrapper.emitted('update:modelValue')).toBeUndefined();
    vi.mocked(folderApi.getFolders).mockResolvedValueOnce([root]);
    await store.loadFolders('knowledge', true);
    await flushPromises();
    expect(wrapper.emitted('update:modelValue')).toEqual([[null]]);
    wrapper.unmount();
  });

  it('does not reset selection when the post-delete reload fails or the displayed cache is temporarily empty', async () => {
    const { wrapper, store } = await selectedLeaf();
    vi.mocked(folderApi.getFolders).mockRejectedValueOnce(new Error('offline'));
    await expect(store.deleteFolder('knowledge', leaf.id)).resolves.toBe(false);
    store.folders.knowledge = [];
    await flushPromises();
    expect(wrapper.emitted('update:modelValue')).toBeUndefined();
    vi.mocked(folderApi.getFolders).mockResolvedValueOnce([root]);
    await store.loadFolders('knowledge', true);
    await flushPromises();
    expect(wrapper.emitted('update:modelValue')).toEqual([[root.id]]);
    wrapper.unmount();
  });

  it('offers a root entry in the tree that returns to the top level', async () => {
    const store = useFolderStore();
    await store.loadFolders('knowledge', true);
    const wrapper = mount(FolderNavigation, {
      props: { scope: 'knowledge', enabled: true, modelValue: leaf.id },
      global: {
        mocks: { $q: { screen: { gt: { sm: true }, lt: { md: false } } } },
        stubs: { ...stubs, 'q-item': { template: '<div class="stub-item"><slot /></div>' } },
        directives: { ClosePopup: {} },
      },
    });
    await flushPromises();
    const rootItem = wrapper.find('.folder-tree .stub-item');
    expect(rootItem.text()).toContain('Hauptverzeichnis');
    await rootItem.trigger('click');
    expect(wrapper.emitted('update:modelValue')).toContainEqual([null]);
    wrapper.unmount();
  });
});
