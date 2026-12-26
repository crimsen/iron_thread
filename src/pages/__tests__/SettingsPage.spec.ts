/**
 * Tests für die Backup-Aktion auf der SettingsPage.
 *
 * Prüft: der `export_backup`-Aufruf mit `dateLabel`, die Fortschritts-Anzeige über
 * das `backup-progress`-Event, sowie Erfolg (shareFile + "Bereit zum Teilen") und
 * Fehlerfall.
 *
 * @vitest-environment happy-dom
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import type * as Quasar from 'quasar';
import SettingsPage from 'src/pages/SettingsPage.vue';

const { invoke, shareFile, notify, listen } = vi.hoisted(() => ({
  invoke: vi.fn(),
  shareFile: vi.fn(),
  notify: vi.fn(),
  listen: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/plugin-store', () => ({
  load: vi.fn().mockResolvedValue({ set: vi.fn(), save: vi.fn() }),
}));
vi.mock('@tauri-apps/plugin-log', () => ({ error: vi.fn(), warn: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('src/utils', async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  shareFile,
}));
vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<typeof Quasar>()),
  Notify: { create: notify },
}));

const stubs = {
  'q-page': { template: '<main><slot /></main>' },
  'q-card': { template: '<section><slot /></section>' },
  'q-card-section': { template: '<div><slot /></div>' },
  'q-btn-toggle': { template: '<div><slot /></div>' },
  'q-select': { template: '<div><slot /></div>' },
  'q-toggle': { template: '<div><slot /></div>' },
  'q-linear-progress': {
    props: ['value', 'indeterminate'],
    template:
      '<div class="stub-progress" :data-value="value" :data-indeterminate="indeterminate" />',
  },
  'q-btn': {
    props: ['label', 'disable'],
    template: '<button class="stub-btn" :data-test="label" :disabled="disable"><slot /></button>',
  },
};

describe('SettingsPage backup', () => {
  beforeEach(() => {
    invoke.mockReset().mockResolvedValue('/data/backup-2026-12-26.zip');
    shareFile.mockReset().mockResolvedValue(undefined);
    listen.mockReset().mockResolvedValue(vi.fn());
    notify.mockReset();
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

    // Keep the export pending so the running state stays visible.
    let resolveExport: (path: string) => void = () => {};
    invoke.mockImplementation(() => new Promise<string>((resolve) => (resolveExport = resolve)));

    const wrapper = mount(SettingsPage, { global: { stubs } });
    await wrapper.get('[data-test="Backup erstellen"]').trigger('click');
    await flushPromises();

    expect(listen).toHaveBeenCalledWith('backup-progress', expect.any(Function));
    handlers[0]?.({ payload: { phase: 'media', currentBytes: 50, totalBytes: 200 } });
    await flushPromises();

    const progress = wrapper.get('.stub-progress');
    expect(progress.attributes('data-value')).toBe('0.25');
    expect(wrapper.text()).toContain('Dateien');

    resolveExport('/data/backup.zip');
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
});
