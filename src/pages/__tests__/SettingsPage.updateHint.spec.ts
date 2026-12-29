/**
 * Tests für den „Updates"-Hinweis auf Nicht-Windows-Plattformen (Linux/macOS,
 * Android, iOS): die Einstellungsseite zeigt die verfügbare Version und einen
 * Link zur Download-Seite — niemals Download oder Installation.
 *
 * @vitest-environment happy-dom
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import type * as Quasar from 'quasar';
import SettingsPage from 'src/pages/SettingsPage.vue';

const { notify, checkUpdateHint, openUrl, getVersion, DOWNLOAD_URL, invoke, isTauri } = vi.hoisted(
  () => ({
    notify: vi.fn(),
    checkUpdateHint: vi.fn(),
    openUrl: vi.fn(),
    getVersion: vi.fn().mockResolvedValue('1.2.0'),
    DOWNLOAD_URL: 'https://github.com/crimsen/iron_thread/releases',
    invoke: vi.fn(),
    isTauri: vi.fn(() => true),
  }),
);

vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<typeof Quasar>()),
  Notify: { create: notify },
  useQuasar: () => ({ dark: { set: vi.fn() } }),
}));
vi.mock('@tauri-apps/api/app', () => ({ getVersion }));
vi.mock('@tauri-apps/api/core', () => ({ invoke, isTauri }));
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl }));
vi.mock('@tauri-apps/plugin-log', () => ({ error: vi.fn(), warn: vi.fn() }));
vi.mock('@tauri-apps/plugin-store', () => ({
  load: vi.fn().mockResolvedValue({ set: vi.fn(), save: vi.fn() }),
}));
vi.mock('src/utils/updater', () => ({
  isUpdaterSupported: () => false,
  checkForUpdate: vi.fn(),
  installUpdate: vi.fn(),
}));
vi.mock('src/utils/nativeDesktop', () => ({ isNativeDesktop: () => false }));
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
vi.mock('src/api/update', () => ({ checkUpdateHint, DOWNLOAD_URL }));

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
  'q-linear-progress': { template: '<div class="stub-progress" />' },
  'q-file': { name: 'q-file', template: '<input />' },
  'q-btn': {
    props: ['label', 'disable'],
    template: '<button class="stub-btn" :data-test="label" :disabled="disable"><slot /></button>',
  },
};

describe('SettingsPage update hint (non-Windows)', () => {
  beforeEach(() => {
    notify.mockReset();
    checkUpdateHint.mockReset();
    openUrl.mockReset().mockResolvedValue(undefined);
    getVersion.mockReset().mockResolvedValue('1.2.0');
    invoke.mockReset();
    isTauri.mockReturnValue(true);
  });

  it('renders the download link once a newer version is found', async () => {
    checkUpdateHint.mockResolvedValue({ version: '1.3.0', notes: 'Fehler behoben' });
    const wrapper = mount(SettingsPage, { global: { stubs } });
    await flushPromises();

    await wrapper.get('[data-update-action="check-hint"]').trigger('click');
    await flushPromises();

    expect(checkUpdateHint).toHaveBeenCalledTimes(1);
    expect(wrapper.text()).toContain('1.3.0');
    expect(wrapper.text()).toContain('Fehler behoben');
    // `get` throws when the button is missing — that is the "link rendered" check.
    const download = wrapper.get('[data-update-action="download"]');

    await download.trigger('click');
    await flushPromises();
    expect(openUrl).toHaveBeenCalledWith(DOWNLOAD_URL);
  });

  it('reports an up-to-date result and keeps the stable download link', async () => {
    checkUpdateHint.mockResolvedValue(null);
    const wrapper = mount(SettingsPage, { global: { stubs } });
    await flushPromises();

    await wrapper.get('[data-update-action="check-hint"]').trigger('click');
    await flushPromises();

    expect(wrapper.text()).toContain('Du hast die neueste Version.');
    // The release page is a fixed, always-available link — shown here as well.
    expect(wrapper.find('[data-update-action="download"]').exists()).toBe(true);
  });

  it('reports a failed check instead of pretending to be up to date', async () => {
    checkUpdateHint.mockRejectedValue(new Error('offline'));
    const wrapper = mount(SettingsPage, { global: { stubs } });
    await flushPromises();

    await wrapper.get('[data-update-action="check-hint"]').trigger('click');
    await flushPromises();

    expect(wrapper.text()).toContain('Nach Updates konnte nicht gesucht werden');
    expect(wrapper.text()).not.toContain('Du hast die neueste Version.');
  });
});
