import { beforeEach, describe, expect, it, vi } from 'vitest';
import { flushPromises, mount } from '@vue/test-utils';
import { addOpenedFiles, clearOpenedFiles, openedFilesState } from 'src/stores/openedFilesStore';
import OpenedPdfDialog from '../OpenedPdfDialog.vue';

const mocks = vi.hoisted(() => ({
  push: vi.fn(),
  notify: vi.fn(),
  saveKnowledge: vi.fn(),
  attachKnowledgeFiles: vi.fn(),
  attachPdfsToPattern: vi.fn(),
  generatePdfThumbnail: vi.fn(),
  loadFolders: vi.fn(),
  knowledgeEntries: [] as {
    id: string;
    name: string;
    notes: string | null;
    folderId: string;
    files: [];
  }[],
  routeName: 'knowledge',
}));
vi.mock('vue-router', () => ({
  useRouter: () => ({
    push: mocks.push,
    currentRoute: {
      get value() {
        return { name: mocks.routeName };
      },
    },
  }),
}));
vi.mock('quasar', () => ({ useQuasar: () => ({ notify: mocks.notify }) }));
vi.mock('src/stores/patternStore', () => ({
  usePatternStore: () => ({ patterns: [{ id: 'p1', name: 'Hose' }], loadPatterns: vi.fn() }),
}));
vi.mock('src/stores/knowledgeStore', () => ({
  useKnowledgeStore: () => ({
    entries: mocks.knowledgeEntries,
    loadKnowledge: vi.fn(),
    saveKnowledge: mocks.saveKnowledge,
    attachKnowledgeFiles: mocks.attachKnowledgeFiles,
  }),
}));
vi.mock('src/stores/folderStore', () => ({
  useFolderStore: () => ({
    loadFolders: mocks.loadFolders,
    folders: {
      knowledge: [
        { id: 'f1', name: 'Techniken', scope: 'knowledge', parentId: null },
        { id: 'f2', name: 'Material', scope: 'knowledge', parentId: null },
      ],
    },
  }),
}));
vi.mock('src/utils', () => ({
  attachPdfsToPattern: mocks.attachPdfsToPattern,
  generatePdfThumbnail: mocks.generatePdfThumbnail,
}));

const slot = { template: '<div><slot /></div>' };
const stubs = {
  'q-dialog': { props: ['modelValue'], template: '<div v-if="modelValue"><slot /></div>' },
  'q-card': slot,
  'q-card-section': slot,
  'q-card-actions': slot,
  'q-icon': true,
  'q-btn': {
    props: ['label', 'disable'],
    template: '<button :disabled="disable">{{ label }}</button>',
  },
  'q-option-group': {
    template:
      '<button class="knowledge-target" @click="$emit(\'update:modelValue\', \'knowledge\')">Wissen</button>',
  },
  'q-select': {
    props: ['options'],
    template:
      '<div><button v-for="option in options" :key="option.value" class="existing-target" @click="$emit(\'update:modelValue\', option.value)">{{ option.label }}</button></div>',
  },
  KnowledgeEditor: {
    props: ['entry', 'initialFiles'],
    template: '<div class="knowledge-editor">{{ initialFiles[0].displayName }}</div>',
  },
};

const receivedPdf = { path: '/data/pattern/received.pdf', name: 'Anleitung.pdf' };
const newFile = {
  path: receivedPdf.path,
  displayName: receivedPdf.name,
  previewPath: '/data/pattern/received.thumb.png',
};

beforeEach(() => {
  vi.resetAllMocks();
  clearOpenedFiles();
  addOpenedFiles([receivedPdf]);
  mocks.generatePdfThumbnail.mockResolvedValue(newFile.previewPath);
  mocks.loadFolders.mockResolvedValue([]);
  mocks.routeName = 'knowledge';
  mocks.push.mockImplementation(async ({ name }: { name: string }) => {
    mocks.routeName = name;
  });
  mocks.knowledgeEntries.splice(0, mocks.knowledgeEntries.length, {
    id: 'k1',
    name: 'Säume',
    notes: null,
    folderId: 'f1',
    files: [],
  });
});

describe('OpenedPdfDialog', () => {
  it('keeps the PDF queue if navigation to a new pattern is canceled', async () => {
    mocks.push.mockResolvedValueOnce({ type: 4 });
    const wrapper = mount(OpenedPdfDialog, { global: { stubs } });
    await flushPromises();
    const button = wrapper.findAll('button').find((item) => item.text() === 'Neues Schnittmuster')!;
    await button.trigger('click');
    await flushPromises();
    expect(openedFilesState.handoff).toBe(false);
    expect(openedFilesState.pending).toEqual([receivedPdf]);
    await button.trigger('click');
    await flushPromises();
    expect(openedFilesState.handoff).toBe(true);
    expect(mocks.push).toHaveBeenCalledTimes(2);
    wrapper.unmount();
  });

  it('hands off a new pattern without navigation when already on the pattern page', async () => {
    mocks.routeName = 'patterns';
    const wrapper = mount(OpenedPdfDialog, { global: { stubs } });
    await flushPromises();
    await wrapper
      .findAll('button')
      .find((item) => item.text() === 'Neues Schnittmuster')!
      .trigger('click');
    expect(openedFilesState.handoff).toBe(true);
    expect(mocks.push).not.toHaveBeenCalled();
    wrapper.unmount();
  });
  it('distinguishes matching names by folder path and notes even without folder navigation', async () => {
    mocks.knowledgeEntries.push(
      { id: 'k2', name: 'Säume', folderId: 'f2', notes: null, files: [] },
      { id: 'k3', name: 'Säume', folderId: 'f1', notes: 'Für dicken Wollstoff', files: [] },
      { id: 'k4', name: 'Säume', folderId: 'f1', notes: null, files: [] },
    );
    const wrapper = mount(OpenedPdfDialog, { global: { stubs } });
    await wrapper.get('.knowledge-target').trigger('click');
    await flushPromises();
    const labels = wrapper.findAll('.existing-target').map((button) => button.text());
    expect(new Set(labels).size).toBe(4);
    expect(labels.some((label) => label.includes('Material'))).toBe(true);
    expect(
      labels.some((label) => label.includes('Techniken') && label.includes('Für dicken Wollstoff')),
    ).toBe(true);
    expect(labels).toContain('Säume · Techniken · k4');
    expect(mocks.loadFolders).toHaveBeenCalledWith('knowledge', true);
    wrapper.unmount();
  });
  it('passes the staged PDFs to a new knowledge entry without taking the pattern handoff', async () => {
    const wrapper = mount(OpenedPdfDialog, { global: { stubs } });
    await wrapper.get('.knowledge-target').trigger('click');
    await flushPromises();
    const button = wrapper
      .findAll('button')
      .find((item) => item.text() === 'Neuer Wissenseintrag')!;
    await button.trigger('click');
    await flushPromises();
    expect(wrapper.get('.knowledge-editor').text()).toBe(receivedPdf.name);
    expect(openedFilesState.handoff).toBe(false);
    expect(openedFilesState.pending).toEqual([receivedPdf]);
    wrapper.unmount();
  });

  it('appends to existing knowledge without modifying its files or losing newly queued PDFs', async () => {
    const wrapper = mount(OpenedPdfDialog, { global: { stubs } });
    await wrapper.get('.knowledge-target').trigger('click');
    await flushPromises();
    await wrapper.get('.existing-target').trigger('click');
    const nextPdf = { path: '/data/pattern/next.pdf', name: 'Nächstes.pdf' };
    mocks.attachKnowledgeFiles.mockImplementationOnce(async () => {
      addOpenedFiles([nextPdf]);
    });
    const button = wrapper
      .findAll('button')
      .find((item) => item.text() === 'Zu ausgewähltem Wissenseintrag hinzufügen')!;
    await button.trigger('click');
    await flushPromises();
    expect(mocks.attachKnowledgeFiles).toHaveBeenCalledExactlyOnceWith('k1', [newFile]);
    expect(mocks.saveKnowledge).not.toHaveBeenCalled();
    expect(mocks.attachPdfsToPattern).not.toHaveBeenCalled();
    expect(openedFilesState.pending).toEqual([nextPdf]);
    wrapper.unmount();
  });

  it('keeps new pattern handoff as its original route and flag', async () => {
    const wrapper = mount(OpenedPdfDialog, { global: { stubs } });
    await flushPromises();
    const button = wrapper.findAll('button').find((item) => item.text() === 'Neues Schnittmuster')!;
    await button.trigger('click');
    expect(mocks.push).toHaveBeenCalledExactlyOnceWith({ name: 'patterns' });
    expect(openedFilesState.handoff).toBe(true);
    wrapper.unmount();
  });
});
