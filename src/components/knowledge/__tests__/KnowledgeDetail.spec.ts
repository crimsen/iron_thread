import { beforeEach, describe, expect, it, vi } from 'vitest';
import { flushPromises, mount } from '@vue/test-utils';
import KnowledgeDetail from '../KnowledgeDetail.vue';
import type { Knowledge } from 'src/types/extendedKnowledge';

const mocks = vi.hoisted(() => ({
  desktop: vi.fn(),
  invoke: vi.fn(),
  openPath: vi.fn(),
  shareFile: vi.fn(),
  exists: vi.fn(),
}));
vi.mock('src/utils/nativeDesktop', () => ({ isNativeDesktop: mocks.desktop }));
vi.mock('src/utils', () => ({ shareFile: mocks.shareFile }));
vi.mock('src/stores/knowledgeStore', () => ({ useKnowledgeStore: () => ({}) }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: mocks.invoke,
  convertFileSrc: (path: string) => path,
}));
vi.mock('@tauri-apps/plugin-opener', () => ({ openPath: mocks.openPath }));
vi.mock('@tauri-apps/plugin-fs', () => ({ exists: mocks.exists }));

const file = {
  id: 'pdf',
  path: '/app/knowledge/pdf.pdf',
  previewPath: '/app/knowledge/pdf.thumb.png',
  displayName: 'Anleitung.pdf',
};
const entry: Knowledge = { id: 'entry', name: 'Säume', notes: null, folderId: null, files: [file] };
const slot = { template: '<div><slot /></div>' };
const stubs = {
  'q-dialog': { props: ['modelValue'], template: '<div v-if="modelValue"><slot /></div>' },
  'q-card': slot,
  'q-card-section': slot,
  'q-card-actions': slot,
  'q-btn': { props: ['label'], template: '<button>{{ label }}<slot /></button>' },
  'q-list': slot,
  'q-menu': slot,
  'q-item': { template: '<div class="item"><slot /></div>' },
  'q-item-section': slot,
  'q-icon': true,
  'q-img': true,
  FolderPath: true,
};

function mountDetail(desktop: boolean) {
  mocks.desktop.mockReturnValue(desktop);
  return mount(KnowledgeDetail, {
    props: { entry, foldersEnabled: false },
    global: { stubs, directives: { ClosePopup: {} } },
  });
}

beforeEach(() => {
  vi.resetAllMocks();
  mocks.exists.mockResolvedValue(true);
});

describe('KnowledgeDetail original actions', () => {
  it('reprobes an open preview after entry refresh at the same path and ignores an earlier probe', async () => {
    let finish!: (available: boolean) => void;
    mocks.exists.mockImplementationOnce(
      () =>
        new Promise<boolean>((resolve) => {
          finish = resolve;
        }),
    );
    const wrapper = mountDetail(true);
    await wrapper.get('button[aria-label="Vorschau für „Anleitung.pdf“"]').trigger('click');
    await wrapper.setProps({
      entry: { ...entry, files: [{ ...file, displayName: 'Anhang.pdf' }] },
    });
    await flushPromises();
    finish(false);
    await flushPromises();
    expect(mocks.exists.mock.calls).toEqual([[file.path], [file.path]]);
    expect(wrapper.get('.knowledge-preview').text()).toContain('Anhang.pdf');
    expect(wrapper.text()).not.toContain('auf diesem Gerät noch nicht verfügbar');
    wrapper.unmount();
  });
  it('shares mobile originals from the file menu and the preview footer without using the opener', async () => {
    const wrapper = mountDetail(false);
    await wrapper
      .findAll('.item')
      .find((row) => row.text() === 'Teilen')!
      .trigger('click');
    await wrapper.get('button[aria-label="Vorschau für „Anleitung.pdf“"]').trigger('click');
    await flushPromises();
    await wrapper
      .get('.knowledge-preview')
      .findAll('button')
      .find((button) => button.text() === 'Teilen')!
      .trigger('click');
    expect(mocks.shareFile.mock.calls).toEqual([[file.path], [file.path]]);
    expect(mocks.openPath).not.toHaveBeenCalled();
    expect(wrapper.text()).not.toContain('Kopie speichern');
    wrapper.unmount();
  });

  it('keeps desktop opening and saving a copy on the original', async () => {
    const wrapper = mountDetail(true);
    await wrapper
      .findAll('.item')
      .find((row) => row.text() === 'Öffnen')!
      .trigger('click');
    await wrapper
      .findAll('.item')
      .find((row) => row.text().startsWith('Kopie speichern'))!
      .trigger('click');
    expect(mocks.openPath).toHaveBeenCalledExactlyOnceWith(file.path);
    expect(mocks.invoke).toHaveBeenCalledExactlyOnceWith('save_media_copy', {
      source: file.path,
      suggestedName: file.displayName,
    });
    expect(mocks.shareFile).not.toHaveBeenCalled();
    wrapper.unmount();
  });
});
