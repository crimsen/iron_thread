import { afterEach, describe, expect, it, vi } from 'vitest';
import { flushPromises, mount } from '@vue/test-utils';
import SyncDataRefresh from 'src/components/sync/SyncDataRefresh.vue';

const mocks = vi.hoisted(() => ({
  callback: undefined as (() => void) | undefined,
  unlisten: vi.fn(),
  loadFabrics: vi.fn(),
  loadingFabricXProject: vi.fn(),
  loadPatterns: vi.fn(),
  loadProjects: vi.fn(),
  loadPersons: vi.fn(),
  loadKindOfFabrics: vi.fn(),
  loadKnowledge: vi.fn(),
  loadFolders: vi.fn(),
}));

vi.mock('src/api/sync', () => ({
  onDataChanged: vi.fn(async (callback: () => void) => {
    mocks.callback = callback;
    return mocks.unlisten;
  }),
}));
vi.mock('src/stores/fabricStore', () => ({
  useFabricStore: () => ({ loadFabrics: mocks.loadFabrics }),
}));
vi.mock('src/stores/fabricXProject', () => ({
  useFabricXProject: () => ({ loadingFabricXProject: mocks.loadingFabricXProject }),
}));
vi.mock('src/stores/patternStore', () => ({
  usePatternStore: () => ({ loadPatterns: mocks.loadPatterns }),
}));
vi.mock('src/stores/projectStore', () => ({
  useProjectStore: () => ({ loadProjects: mocks.loadProjects }),
}));
vi.mock('src/stores/personStore', () => ({
  usePersonStore: () => ({ loadPersons: mocks.loadPersons }),
}));
vi.mock('src/stores/kindOfFabricStore', () => ({
  useKindOfFabricStore: () => ({ loadKindOfFabrics: mocks.loadKindOfFabrics }),
}));
vi.mock('src/stores/folderStore', () => ({
  useFolderStore: () => ({ loadFolders: mocks.loadFolders }),
}));
vi.mock('src/stores/knowledgeStore', () => ({
  useKnowledgeStore: () => ({ loadKnowledge: mocks.loadKnowledge }),
}));

afterEach(() => {
  vi.useRealTimers();
  vi.clearAllMocks();
  mocks.callback = undefined;
});

describe('SyncDataRefresh', () => {
  it('debounces sync events and force reloads every list', async () => {
    vi.useFakeTimers();
    const wrapper = mount(SyncDataRefresh);
    await flushPromises();

    mocks.callback?.();
    await vi.advanceTimersByTimeAsync(200);
    mocks.callback?.();
    await vi.advanceTimersByTimeAsync(299);
    expect(mocks.loadFabrics).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);

    expect(mocks.loadFabrics).toHaveBeenCalledExactlyOnceWith(true);
    expect(mocks.loadingFabricXProject).toHaveBeenCalledExactlyOnceWith(true);
    expect(mocks.loadPatterns).toHaveBeenCalledExactlyOnceWith(true);
    expect(mocks.loadProjects).toHaveBeenCalledExactlyOnceWith(true);
    expect(mocks.loadPersons).toHaveBeenCalledExactlyOnceWith(true);
    expect(mocks.loadKindOfFabrics).toHaveBeenCalledExactlyOnceWith(true);
    expect(mocks.loadKnowledge).toHaveBeenCalledExactlyOnceWith(true);
    expect(mocks.loadFolders).toHaveBeenCalledWith('knowledge', true);
    expect(mocks.loadFolders).toHaveBeenCalledTimes(5);
    wrapper.unmount();
    expect(mocks.unlisten).toHaveBeenCalledOnce();
  });

  it('runs only one follow-up refresh for events received while loading', async () => {
    vi.useFakeTimers();
    let finishRefresh!: () => void;
    mocks.loadFabrics.mockImplementationOnce(
      () => new Promise<void>((resolve) => (finishRefresh = resolve)),
    );
    const wrapper = mount(SyncDataRefresh);
    await flushPromises();

    mocks.callback?.();
    await vi.advanceTimersByTimeAsync(300);
    mocks.callback?.();
    await vi.advanceTimersByTimeAsync(300);
    mocks.callback?.();
    await vi.advanceTimersByTimeAsync(300);
    expect(mocks.loadFabrics).toHaveBeenCalledTimes(1);

    finishRefresh();
    await vi.advanceTimersByTimeAsync(0);
    await flushPromises();
    expect(mocks.loadFabrics).toHaveBeenCalledTimes(2);
    wrapper.unmount();
  });
});
