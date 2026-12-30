import { beforeEach, describe, expect, it, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import type * as Quasar from 'quasar';
import AboutPage from 'src/pages/AboutPage.vue';

const { openUrl, notify, shareDebugLogs, saveDebugLogsToFile, isNativeDesktop } = vi.hoisted(
  () => ({
    openUrl: vi.fn(),
    notify: vi.fn(),
    shareDebugLogs: vi.fn(),
    saveDebugLogsToFile: vi.fn(),
    isNativeDesktop: vi.fn(),
  }),
);
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl }));
vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<typeof Quasar>()),
  Notify: { create: notify },
}));
vi.mock('@tauri-apps/api/app', () => ({ getVersion: vi.fn().mockResolvedValue('1.0.0') }));
vi.mock('src/utils', () => ({ shareDebugLogs }));
vi.mock('src/utils/nativeDesktop', () => ({ isNativeDesktop }));
vi.mock('src/utils/desktopDiagnostics', () => ({ saveDebugLogsToFile }));

const stubs = {
  'q-page': { template: '<main><slot /></main>' },
  'q-card': { template: '<section><slot /></section>' },
  'q-list': { template: '<div><slot /></div>' },
  'q-item': { template: '<div><slot /></div>' },
  'q-item-section': { template: '<div><slot /></div>' },
  'q-item-label': { template: '<span><slot /></span>' },
  'q-icon': true,
  'q-expansion-item': { template: '<div><slot /></div>' },
  'q-btn': {
    props: ['label', 'icon'],
    template: '<button class="stub-btn" :data-test="label">{{ label }}</button>',
  },
};

describe('AboutPage external links', () => {
  beforeEach(() => {
    openUrl.mockReset().mockResolvedValue(undefined);
    notify.mockReset();
  });

  it('opens the privacy and public support pages', async () => {
    const wrapper = mount(AboutPage, { global: { stubs } });
    await wrapper.get('[data-test="Datenschutz"]').trigger('click');
    await wrapper.get('[data-test="Hilfe & Rückmeldung"]').trigger('click');
    expect(openUrl).toHaveBeenNthCalledWith(
      1,
      'https://crimsen.github.io/iron_thread/privacy.html',
    );
    expect(openUrl).toHaveBeenNthCalledWith(2, 'https://github.com/crimsen/iron_thread/issues');
  });

  it('shows a message if the system cannot open a link', async () => {
    openUrl.mockRejectedValueOnce(new Error('blocked'));
    const wrapper = mount(AboutPage, { global: { stubs } });
    await wrapper.get('[data-test="Datenschutz"]').trigger('click');
    await flushPromises();
    expect(notify).toHaveBeenCalledWith(expect.objectContaining({ type: 'negative' }));
  });
});

describe('AboutPage log export', () => {
  const exportButton = '[data-test="Debug-Logs exportieren"]';

  beforeEach(() => {
    notify.mockReset();
    shareDebugLogs.mockReset();
    saveDebugLogsToFile.mockReset();
    isNativeDesktop.mockReset();
  });

  it('saves to a chosen file on desktop and confirms', async () => {
    isNativeDesktop.mockReturnValue(true);
    saveDebugLogsToFile.mockResolvedValue('/home/user/iron-thread-logs.tar.xz');
    const wrapper = mount(AboutPage, { global: { stubs } });

    await wrapper.get(exportButton).trigger('click');
    await flushPromises();

    expect(saveDebugLogsToFile).toHaveBeenCalled();
    expect(shareDebugLogs).not.toHaveBeenCalled();
    expect(notify).toHaveBeenCalledWith(
      expect.objectContaining({ type: 'positive', message: 'Kopie gespeichert' }),
    );
  });

  it('stays silent when the desktop save dialog is cancelled', async () => {
    isNativeDesktop.mockReturnValue(true);
    saveDebugLogsToFile.mockResolvedValue(null);
    const wrapper = mount(AboutPage, { global: { stubs } });

    await wrapper.get(exportButton).trigger('click');
    await flushPromises();

    expect(notify).not.toHaveBeenCalled();
  });

  it('reports a failed desktop save', async () => {
    isNativeDesktop.mockReturnValue(true);
    saveDebugLogsToFile.mockRejectedValue(new Error('disk full'));
    const wrapper = mount(AboutPage, { global: { stubs } });

    await wrapper.get(exportButton).trigger('click');
    await flushPromises();

    expect(notify).toHaveBeenCalledWith(expect.objectContaining({ type: 'negative' }));
  });

  it('shares the logs on mobile and reports a failure', async () => {
    isNativeDesktop.mockReturnValue(false);
    shareDebugLogs.mockResolvedValue(null);
    const wrapper = mount(AboutPage, { global: { stubs } });

    await wrapper.get(exportButton).trigger('click');
    await flushPromises();

    expect(shareDebugLogs).toHaveBeenCalled();
    expect(saveDebugLogsToFile).not.toHaveBeenCalled();
    expect(notify).toHaveBeenCalledWith(expect.objectContaining({ type: 'negative' }));
  });
});
