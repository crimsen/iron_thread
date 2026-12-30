/**
 * Fokussierte Tests für den „Updates"-Abschnitt der SettingsPage (Windows-Desktop).
 *
 * Deckt Anzeige der Version, „aktuell", gefundenes Update mit Dialog, Installation
 * mit Fortschritt, Fehlerpfade und die Re-Entrancy-Guards ab.
 *
 * @vitest-environment happy-dom
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import type * as Quasar from 'quasar';
import SettingsPage from 'src/pages/SettingsPage.vue';

const { notify, isUpdaterSupported, checkForUpdate, installUpdate, getVersion } = vi.hoisted(
  () => ({
    notify: vi.fn(),
    isUpdaterSupported: vi.fn(() => true),
    checkForUpdate: vi.fn(),
    installUpdate: vi.fn(),
    getVersion: vi.fn().mockResolvedValue('1.2.0'),
  }),
);

vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<typeof Quasar>()),
  Notify: { create: notify },
  useQuasar: () => ({ dark: { set: vi.fn() } }),
}));
vi.mock('@tauri-apps/api/app', () => ({ getVersion }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/plugin-log', () => ({ error: vi.fn(), warn: vi.fn() }));
vi.mock('@tauri-apps/plugin-store', () => ({
  load: vi.fn().mockResolvedValue({ set: vi.fn(), save: vi.fn() }),
}));
vi.mock('src/utils/updater', () => ({
  isUpdaterSupported,
  checkForUpdate,
  installUpdate,
}));
vi.mock('src/utils/nativeDesktop', () => ({ isNativeDesktop: () => true }));
vi.mock('src/utils/settings', () => ({ saveSettings: vi.fn() }));
vi.mock('src/utils/systemBars', () => ({ applySystemBarIcons: vi.fn() }));
vi.mock('src/utils/orientation', () => ({
  applyOrientation: vi.fn(),
  supportsOrientation: () => false,
}));
vi.mock('src/utils', async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  shareFile: vi.fn(),
  pickRestoreBackup: vi.fn(),
}));

const stubs = {
  PairedDevicesSection: { template: '<div />' },
  'q-page': { template: '<main><slot /></main>' },
  'q-card': { template: '<section><slot /></section>' },
  'q-card-section': { template: '<div><slot /></div>' },
  'q-card-actions': { template: '<div><slot /></div>' },
  'q-separator': { template: '<hr />' },
  'q-btn-toggle': { template: '<div><slot /></div>' },
  'q-select': { name: 'q-select', props: ['modelValue'], template: '<div><slot /></div>' },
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
  'q-file': { name: 'q-file', template: '<input />' },
  'q-btn': {
    props: ['label', 'disable'],
    template: '<button class="stub-btn" :data-test="label" :disabled="disable"><slot /></button>',
  },
};

/** The update confirmation dialog (the restore dialog is always present too). */
const updateDialog = (wrapper: ReturnType<typeof mount>) =>
  wrapper.findAll('.stub-dialog').find((d) => d.find('[data-update-action="install"]').exists());

/** Mount, run the check and wait for the update dialog to be offered. */
const offerUpdate = async (update: unknown = { version: '1.3.0', body: 'Fehler behoben' }) => {
  checkForUpdate.mockResolvedValue(update);
  const wrapper = mount(SettingsPage, { global: { stubs } });
  await wrapper.get('[data-update-action="check"]').trigger('click');
  await flushPromises();
  return wrapper;
};

describe('SettingsPage updates', () => {
  beforeEach(() => {
    notify.mockReset();
    isUpdaterSupported.mockReturnValue(true);
    checkForUpdate.mockReset();
    installUpdate.mockReset().mockResolvedValue(undefined);
    getVersion.mockReset().mockResolvedValue('1.2.0');
  });

  it('shows the card with the current version', async () => {
    const wrapper = mount(SettingsPage, { global: { stubs } });
    await flushPromises();

    expect(wrapper.find('[data-update-action="check"]').exists()).toBe(true);
    expect(wrapper.text()).toContain('Version: 1.2.0');
  });

  it('reports an up-to-date result', async () => {
    checkForUpdate.mockResolvedValue(null);
    const wrapper = mount(SettingsPage, { global: { stubs } });
    await wrapper.get('[data-update-action="check"]').trigger('click');
    await flushPromises();

    expect(wrapper.text()).toContain('Du hast die neueste Version.');
    expect(updateDialog(wrapper)?.attributes('data-open')).toBe('false');
  });

  it('reports a failed check instead of pretending to be up to date', async () => {
    checkForUpdate.mockRejectedValue(new Error('offline'));
    const wrapper = mount(SettingsPage, { global: { stubs } });
    await wrapper.get('[data-update-action="check"]').trigger('click');
    await flushPromises();

    expect(wrapper.text()).toContain('Nach Updates konnte nicht gesucht werden');
    expect(wrapper.text()).not.toContain('Du hast die neueste Version.');
    expect(updateDialog(wrapper)?.attributes('data-open')).toBe('false');
  });

  it('offers a found update with notes and installs only after confirmation', async () => {
    const update = { version: '1.3.0', body: 'Fehler behoben' };
    const wrapper = await offerUpdate(update);

    const dialog = updateDialog(wrapper);
    expect(dialog?.attributes('data-open')).toBe('true');
    expect(dialog?.text()).toContain('1.3.0');
    expect(dialog?.text()).toContain('Fehler behoben');
    expect(installUpdate).not.toHaveBeenCalled();

    await wrapper.get('[data-update-action="install"]').trigger('click');
    await flushPromises();

    expect(installUpdate).toHaveBeenCalledWith(update, expect.any(Function));
  });

  it('tracks download progress while installing', async () => {
    const wrapper = await offerUpdate();
    // Keep the install pending so the progress UI stays mounted.
    installUpdate.mockImplementation(async (_u, onProgress) => {
      onProgress({ downloaded: 25, total: 100 });
      await new Promise(() => {});
    });

    await wrapper.get('[data-update-action="install"]').trigger('click');
    await flushPromises();

    const progress = wrapper.get('.stub-progress');
    expect(progress.attributes('data-value')).toBe('0.25');
    expect(progress.attributes('data-indeterminate')).toBe('false');
    // On Windows the install never resolves (the plugin exits the process), so the
    // last reachable state is the download.
    expect(wrapper.text()).toContain('Update wird heruntergeladen');
  });

  it('shows an indeterminate progress bar until the size is known', async () => {
    const wrapper = await offerUpdate();
    installUpdate.mockImplementation(async () => new Promise(() => {}));

    await wrapper.get('[data-update-action="install"]').trigger('click');
    await flushPromises();

    expect(wrapper.get('.stub-progress').attributes('data-indeterminate')).toBe('true');
  });

  it('surfaces an installation failure and allows a retry', async () => {
    const wrapper = await offerUpdate();
    installUpdate.mockRejectedValueOnce(new Error('boom'));

    await wrapper.get('[data-update-action="install"]').trigger('click');
    await flushPromises();

    expect(notify).toHaveBeenCalledWith(
      expect.objectContaining({
        type: 'negative',
        message: 'Das Update konnte nicht installiert werden.',
      }),
    );
    // The button is usable again, so the user can retry the same offer.
    expect(wrapper.get('[data-update-action="install"]').attributes('disabled')).toBeUndefined();

    await wrapper.get('[data-update-action="install"]').trigger('click');
    await flushPromises();

    expect(installUpdate).toHaveBeenCalledTimes(2);
  });

  it('ignores a second check while one is running', async () => {
    checkForUpdate.mockImplementation(() => new Promise(() => {}));
    const wrapper = mount(SettingsPage, { global: { stubs } });

    await wrapper.get('[data-update-action="check"]').trigger('click');
    await wrapper.get('[data-update-action="check"]').trigger('click');
    await flushPromises();

    expect(checkForUpdate).toHaveBeenCalledTimes(1);
  });

  it('ignores a second install while one is running', async () => {
    const wrapper = await offerUpdate();
    installUpdate.mockImplementation(() => new Promise(() => {}));

    await wrapper.get('[data-update-action="install"]').trigger('click');
    await flushPromises();
    // The button is disabled while installing, so a second click cannot start again.
    expect(wrapper.get('[data-update-action="install"]').attributes('disabled')).toBeDefined();
    await wrapper.get('[data-update-action="install"]').trigger('click');
    await flushPromises();

    expect(installUpdate).toHaveBeenCalledTimes(1);
  });
});
