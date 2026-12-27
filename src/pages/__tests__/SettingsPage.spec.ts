/**
 * Tests für die Backup-/Restore-Aktionen auf der SettingsPage.
 *
 * Deckt Export ab (dateLabel, Fortschritt, Erfolg, Fehler) und Restore
 * (Staging in die Cache-Inbox, import_backup, Bestätigungsdialog, confirm/cancel,
 * optionale Vorabsicherung, Fehlerpfad).
 *
 * @vitest-environment happy-dom
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import type * as Quasar from 'quasar';
import SettingsPage from 'src/pages/SettingsPage.vue';

const { invoke, shareFile, notify, listen, mkdir, writeFile } = vi.hoisted(() => ({
  invoke: vi.fn(),
  shareFile: vi.fn(),
  notify: vi.fn(),
  listen: vi.fn(),
  mkdir: vi.fn(),
  writeFile: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/path', () => ({
  appCacheDir: vi.fn().mockResolvedValue('/cache'),
  appDataDir: vi.fn().mockResolvedValue('/data'),
  join: vi.fn(async (...parts: string[]) => parts.join('/')),
}));
vi.mock('@tauri-apps/plugin-fs', () => ({ mkdir, writeFile, remove: vi.fn() }));
vi.mock('@tauri-apps/plugin-store', () => ({
  load: vi.fn().mockResolvedValue({ set: vi.fn(), save: vi.fn() }),
}));
vi.mock('@tauri-apps/plugin-log', () => ({ error: vi.fn(), warn: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('src/utils', async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  shareFile,
}));
vi.mock('src/utils/orientation', () => ({
  applyOrientation: vi.fn(),
  supportsOrientation: vi.fn(),
}));
vi.mock('src/utils/settings', () => ({ saveSettings: vi.fn() }));
vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<typeof Quasar>()),
  Notify: { create: notify },
}));

const stubs = {
  'q-page': { template: '<main><slot /></main>' },
  'q-card': { template: '<section><slot /></section>' },
  'q-card-section': { template: '<div><slot /></div>' },
  'q-card-actions': { template: '<div><slot /></div>' },
  'q-separator': { template: '<hr />' },
  'q-btn-toggle': { template: '<div><slot /></div>' },
  'q-select': {
    name: 'q-select',
    props: ['modelValue'],
    emits: ['update:model-value'],
    template: '<div><slot /></div>',
  },
  'q-toggle': { template: '<div><slot /></div>' },
  'q-dialog': {
    props: ['modelValue'],
    template: '<div class="stub-dialog" :data-open="modelValue"><slot /></div>',
  },
  'q-linear-progress': {
    props: ['value', 'indeterminate'],
    template:
      '<div class="stub-progress" :data-value="value" :data-indeterminate="indeterminate" />',
  },
  'q-file': {
    name: 'q-file',
    props: ['modelValue', 'accept'],
    emits: ['update:model-value'],
    template: '<input class="stub-q-file" :accept="accept" />',
    methods: {
      pickFiles() {
        (this as unknown as { $emit: (e: string, f: File) => void }).$emit(
          'update:model-value',
          new File(['x'], 'backup.tar.xz', { type: 'application/x-xz' }),
        );
      },
    },
  },
  'q-btn': {
    props: ['label', 'disable'],
    template: '<button class="stub-btn" :data-test="label" :disabled="disable"><slot /></button>',
  },
};

const preview = {
  createdAt: 1798301119,
  appVersion: '1.2.3',
  formatVersion: 2,
  fileCount: 7,
  counts: { patterns: 1, fabrics: 2, projects: 3, files: 4 },
};

/** Mount and stage a restore file via the hidden q-file stub. */
const stageAndOpenDialog = async () => {
  const wrapper = mount(SettingsPage, { global: { stubs } });
  const fileComp = wrapper.findComponent({ name: 'q-file' });
  fileComp.vm.pickFiles();
  await flushPromises();
  return wrapper;
};

describe('SettingsPage backup (export)', () => {
  beforeEach(() => {
    invoke.mockReset().mockResolvedValue({
      path: '/data/backup-2026-12-26.zip',
      share: true,
    });
    shareFile.mockReset().mockResolvedValue(undefined);
    listen.mockReset().mockResolvedValue(vi.fn());
    notify.mockReset();
    mkdir.mockReset().mockResolvedValue(undefined);
    writeFile.mockReset().mockResolvedValue(undefined);
  });

  it('invokes export_backup with a yyyy-MM-dd dateLabel and shares the archive', async () => {
    const wrapper = mount(SettingsPage, { global: { stubs } });
    await wrapper.get('[data-test="Backup erstellen"]').trigger('click');
    await flushPromises();

    expect(invoke).toHaveBeenCalledWith('export_backup', {
      dateLabel: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/),
    });
    expect(shareFile).toHaveBeenCalledWith('/data/backup-2026-12-26.zip');
    expect(notify).toHaveBeenCalledWith(
      expect.objectContaining({ type: 'positive', message: 'Bereit zum Teilen' }),
    );
  });

  it('updates the progress bar from the backup-progress event', async () => {
    type ProgressPayload = { phase: string; currentBytes: number; totalBytes: number };
    const handlers: Array<(evt: { payload: ProgressPayload }) => void> = [];
    listen.mockImplementation((_event: string, cb: (evt: { payload: ProgressPayload }) => void) => {
      handlers.push(cb);
      return Promise.resolve(vi.fn());
    });

    let resolveExport: (result: { path: string; share: boolean }) => void = () => {};
    invoke.mockImplementation(
      () => new Promise<{ path: string; share: boolean }>((resolve) => (resolveExport = resolve)),
    );

    const wrapper = mount(SettingsPage, { global: { stubs } });
    await wrapper.get('[data-test="Backup erstellen"]').trigger('click');
    await flushPromises();

    expect(listen).toHaveBeenCalledWith('backup-progress', expect.any(Function));
    handlers[0]?.({ payload: { phase: 'media', currentBytes: 50, totalBytes: 200 } });
    await flushPromises();

    const progress = wrapper.get('.stub-progress');
    expect(progress.attributes('data-value')).toBe('0.25');
    expect(wrapper.text()).toContain('Dateien');

    resolveExport({ path: '/data/backup.zip', share: true });
    await flushPromises();
  });

  it('shows an error toast when the export fails', async () => {
    invoke.mockRejectedValue(new Error('boom'));
    const wrapper = mount(SettingsPage, { global: { stubs } });
    await wrapper.get('[data-test="Backup erstellen"]').trigger('click');
    await flushPromises();

    expect(shareFile).not.toHaveBeenCalled();
    expect(notify).toHaveBeenCalledWith(
      expect.objectContaining({
        type: 'negative',
        message: 'Backup konnte nicht erstellt werden.',
      }),
    );
  });

  it('confirms the saved path on desktop without sharing', async () => {
    invoke.mockResolvedValue({ path: '/home/u/backup.tar.xz', share: false });
    const wrapper = mount(SettingsPage, { global: { stubs } });
    await wrapper.get('[data-test="Backup erstellen"]').trigger('click');
    await flushPromises();

    expect(shareFile).not.toHaveBeenCalled();
    expect(notify).toHaveBeenCalledWith(
      expect.objectContaining({
        type: 'positive',
        message: expect.stringContaining('/home/u/backup.tar.xz'),
      }),
    );
  });

  it('shows no toast when the user cancels the save dialog', async () => {
    invoke.mockResolvedValue(null);
    const wrapper = mount(SettingsPage, { global: { stubs } });
    await wrapper.get('[data-test="Backup erstellen"]').trigger('click');
    await flushPromises();

    expect(shareFile).not.toHaveBeenCalled();
    expect(notify).not.toHaveBeenCalled();
  });
});

describe('SettingsPage restore', () => {
  beforeEach(() => {
    invoke.mockReset();
    shareFile.mockReset().mockResolvedValue(undefined);
    listen.mockReset().mockResolvedValue(vi.fn());
    notify.mockReset();
    mkdir.mockReset().mockResolvedValue(undefined);
    writeFile.mockReset().mockResolvedValue(undefined);
    // import_backup returns the preview.
    invoke.mockImplementation((cmd: string) =>
      cmd === 'import_backup' ? Promise.resolve(preview) : Promise.resolve(true),
    );
  });

  it('stages the file into the cache inbox and calls import_backup with the jobId', async () => {
    await stageAndOpenDialog();

    expect(mkdir).toHaveBeenCalledWith('/cache/restore-inbox', { recursive: true });
    expect(writeFile).toHaveBeenCalledWith(
      expect.stringMatching(/^\/cache\/restore-inbox\/.+\.tar\.xz$/),
      expect.anything(),
    );
    expect(invoke).toHaveBeenCalledWith('import_backup', {
      jobId: expect.stringMatching(/^[0-9a-f-]{36}$/i),
    });
  });

  it('shows the preview details in the confirmation dialog', async () => {
    const wrapper = await stageAndOpenDialog();

    expect(wrapper.find('.stub-dialog').attributes('data-open')).toBe('true');
    const text = wrapper.text();
    expect(text).toContain('1.2.3');
    // createdAt is epoch seconds; a wrong unit would show a 1970 date.
    expect(text).toContain('26.12.2026');
    expect(text).not.toContain('1970');
    expect(text).toContain('Schnittmuster: 1');
    expect(text).toContain('Stoffe: 2');
    expect(text).toContain('Projekte: 3');
    expect(text).toContain('Dateien: 4');
    expect(text).toContain('Alle aktuellen Daten werden durch das Backup ersetzt.');
  });

  it('reloads the app after a successful confirm_restore', async () => {
    const wrapper = await stageAndOpenDialog();
    const reload = vi.fn();
    const original = window.location.reload;
    Object.defineProperty(window, 'location', {
      configurable: true,
      value: { ...window.location, reload },
    });

    await wrapper.get('[data-restore-action="confirm"]').trigger('click');
    await flushPromises();

    expect(invoke).toHaveBeenCalledWith('confirm_restore');
    expect(invoke).not.toHaveBeenCalledWith('plugin:system-bars|relaunch');
    expect(reload).toHaveBeenCalled();
    expect(notify).toHaveBeenCalledWith(
      expect.objectContaining({ type: 'positive', message: 'Daten wiederhergestellt' }),
    );
    expect(wrapper.find('.stub-dialog').attributes('data-open')).toBe('false');

    Object.defineProperty(window, 'location', { configurable: true, value: original });
  });

  it('shows an error toast and does not reload when confirm_restore fails', async () => {
    invoke.mockImplementation((cmd: string) =>
      cmd === 'import_backup' ? Promise.resolve(preview) : Promise.reject(new Error('nope')),
    );
    const wrapper = await stageAndOpenDialog();
    const reload = vi.fn();
    const original = window.location.reload;
    Object.defineProperty(window, 'location', {
      configurable: true,
      value: { ...window.location, reload },
    });

    await wrapper.get('[data-restore-action="confirm"]').trigger('click');
    await flushPromises();

    expect(reload).not.toHaveBeenCalled();
    expect(notify).toHaveBeenCalledWith(
      expect.objectContaining({
        type: 'negative',
        message: 'Backup konnte nicht wiederhergestellt werden.',
      }),
    );

    Object.defineProperty(window, 'location', { configurable: true, value: original });
  });

  it('cancels the restore via cancel_restore', async () => {
    const wrapper = await stageAndOpenDialog();
    await wrapper.get('[data-restore-action="cancel"]').trigger('click');
    await flushPromises();

    expect(invoke).toHaveBeenCalledWith('cancel_restore');
    expect(wrapper.find('.stub-dialog').attributes('data-open')).toBe('false');
  });

  it('runs a pre-restore export when backing up the current state first', async () => {
    invoke.mockImplementation((cmd: string) =>
      cmd === 'import_backup'
        ? Promise.resolve(preview)
        : cmd === 'export_backup'
          ? Promise.resolve({ path: '/data/pre.zip', share: true })
          : Promise.resolve(true),
    );
    const wrapper = await stageAndOpenDialog();
    await wrapper.get('[data-test="Aktuellen Stand zuerst sichern"]').trigger('click');
    await flushPromises();

    expect(invoke).toHaveBeenCalledWith('export_backup', { dateLabel: expect.any(String) });
    expect(shareFile).toHaveBeenCalledWith('/data/pre.zip');
  });

  it('shows an error toast and cleans up when the import fails', async () => {
    const { remove } = await import('@tauri-apps/plugin-fs');
    invoke.mockImplementation((cmd: string) =>
      cmd === 'import_backup' ? Promise.reject(new Error('bad archive')) : Promise.resolve(true),
    );
    await stageAndOpenDialog();

    expect(notify).toHaveBeenCalledWith(
      expect.objectContaining({
        type: 'negative',
        message: 'Backup konnte nicht wiederhergestellt werden.',
      }),
    );
    expect(remove).toHaveBeenCalledWith(
      expect.stringMatching(/^\/cache\/restore-inbox\/.+\.tar\.xz$/),
    );
  });
});

describe('SettingsPage orientation', () => {
  beforeEach(async () => {
    const { applySettings, DEFAULT_SETTINGS } = await import('src/stores/settingsStore');
    applySettings({ ...DEFAULT_SETTINGS });
    const { applyOrientation, supportsOrientation } = await import('src/utils/orientation');
    vi.mocked(applyOrientation).mockReset().mockResolvedValue(undefined);
    vi.mocked(supportsOrientation).mockReset().mockReturnValue(true);
    const { saveSettings } = await import('src/utils/settings');
    vi.mocked(saveSettings).mockReset().mockResolvedValue(undefined);
  });

  it('persists the chosen orientation and applies it immediately', async () => {
    const wrapper = mount(SettingsPage, { global: { stubs } });
    const { applySettings, settingsState } = await import('src/stores/settingsStore');
    const { applyOrientation } = await import('src/utils/orientation');
    const { saveSettings } = await import('src/utils/settings');

    // Simulate the select: v-model writes the store, then calls the change handler.
    applySettings({ orientation: 'landscape' });
    // The orientation select is the second one in the Apperance section.
    const selects = wrapper.findAllComponents({ name: 'q-select' });
    await selects[1]!.vm.$emit('update:model-value', 'landscape');
    await flushPromises();

    expect(settingsState.orientation).toBe('landscape');
    expect(applyOrientation).toHaveBeenCalledWith('landscape');
    expect(saveSettings).toHaveBeenCalledWith(
      expect.objectContaining({ orientation: 'landscape' }),
    );
  });

  it('hides the selector and does not apply on desktop/browser', async () => {
    const { supportsOrientation, applyOrientation } = await import('src/utils/orientation');
    vi.mocked(supportsOrientation).mockReturnValue(false);

    const wrapper = mount(SettingsPage, { global: { stubs } });
    await flushPromises();

    expect(wrapper.find('[data-test="orientation"]').exists()).toBe(false);
    expect(applyOrientation).not.toHaveBeenCalled();
  });

  it('shows the selector in the native mobile app', async () => {
    const wrapper = mount(SettingsPage, { global: { stubs } });
    expect(wrapper.find('[data-test="orientation"]').exists()).toBe(true);
  });
});
