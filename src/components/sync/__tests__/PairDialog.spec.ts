import { mount, flushPromises } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { acceptPairing, beginPairing, onPairingCompleted, pairQrPng } from 'src/api/sync';
import { Notify } from 'quasar';
import type * as Quasar from 'quasar';
import PairDialog from '../PairDialog.vue';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

vi.mock('src/api/sync', () => ({
  beginPairing: vi.fn(),
  pairQrPng: vi.fn(),
  acceptPairing: vi.fn(),
  onPairingCompleted: vi.fn(),
}));

vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<typeof Quasar>()),
  Notify: { create: vi.fn() },
}));

// The live scanner only exists on mobile; these tests cover that path.
vi.mock('src/utils/nativeDesktop', () => ({ isNativeDesktop: () => false }));

const stubs = {
  'q-dialog': { template: '<div><slot /></div>' },
  'q-card': { template: '<div><slot /></div>' },
  'q-card-section': { template: '<div><slot /></div>' },
  'q-btn': { props: ['label'], template: '<button>{{ label }}<slot /></button>' },
  'q-spinner': true,
};

const mountDialog = () => mount(PairDialog, { props: { modelValue: true }, global: { stubs } });

const clickScan = async (wrapper: ReturnType<typeof mountDialog>) => {
  const button = wrapper.findAll('button').find((b) => b.text().includes('QR-Code scannen'));
  expect(button).toBeDefined();
  await button!.trigger('click');
  await flushPromises();
};

describe('PairDialog', () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    vi.mocked(acceptPairing).mockReset();
    vi.mocked(beginPairing).mockReset();
    vi.mocked(pairQrPng).mockReset();
    vi.mocked(onPairingCompleted).mockReset();
    vi.mocked(Notify.create).mockClear();
  });

  it('accepts a scanned pairing code', async () => {
    vi.mocked(invoke).mockResolvedValue('ironthread://pair?host=1.2.3.4');
    vi.mocked(acceptPairing).mockResolvedValue({
      deviceId: 'd1',
      name: null,
      platform: null,
      fingerprint: null,
      sas: '482731',
    });
    const wrapper = mountDialog();

    await clickScan(wrapper);

    expect(invoke).toHaveBeenCalledWith('plugin:qr-scan|scan');
    expect(acceptPairing).toHaveBeenCalledWith('ironthread://pair?host=1.2.3.4');
    expect(wrapper.text()).toContain('482731');
    expect(wrapper.text()).toContain('Code stimmt');
    expect(wrapper.emitted('paired')).toHaveLength(1);
  });

  it('shows no error when the scan was cancelled', async () => {
    vi.mocked(invoke).mockResolvedValue(null);
    const wrapper = mountDialog();

    await clickScan(wrapper);

    expect(acceptPairing).not.toHaveBeenCalled();
    expect(wrapper.text()).not.toContain('Kopplung konnte nicht abgeschlossen werden');
    expect(wrapper.text()).not.toContain('Kein passender QR-Code erkannt');
  });

  it('reports a non-pairing QR code', async () => {
    vi.mocked(invoke).mockResolvedValue('https://example.com');
    const wrapper = mountDialog();

    await clickScan(wrapper);

    expect(acceptPairing).not.toHaveBeenCalled();
    expect(wrapper.text()).toContain('Kein passender QR-Code erkannt');
  });

  it('closes the QR display when pairing completes so the global SAS dialog can take over', async () => {
    let completed:
      | ((pairing: {
          deviceId: string;
          name: string | null;
          platform: string | null;
          sas: string;
        }) => void)
      | undefined;
    const unlisten = vi.fn();
    vi.mocked(beginPairing).mockResolvedValue({
      payload: 'pair payload',
      fingerprint: 'fp',
      addr: 'addr',
    });
    vi.mocked(pairQrPng).mockResolvedValue('data:image/png;base64,qr');
    vi.mocked(onPairingCompleted).mockImplementation(async (callback) => {
      completed = callback;
      return unlisten;
    });
    const wrapper = mountDialog();
    await wrapper
      .findAll('button')
      .find((button) => button.text().includes('QR-Code anzeigen'))!
      .trigger('click');
    await flushPromises();

    completed?.({ deviceId: 'd2', name: 'Nähgerät', platform: null, sas: '48-2731' });
    await flushPromises();
    expect(wrapper.text()).not.toContain('482731');
    expect(wrapper.text()).not.toContain('Nähgerät wurde gekoppelt');
    expect(wrapper.emitted('paired')).toHaveLength(1);
    expect(unlisten).toHaveBeenCalledOnce();
  });

  it('shows a friendly QR display without pairing details', async () => {
    vi.mocked(beginPairing).mockResolvedValue({
      payload: 'ironthread://pair?secret=private',
      fingerprint: 'private-fingerprint',
      addr: '192.168.1.2:1234',
    });
    vi.mocked(pairQrPng).mockResolvedValue('data:image/png;base64,qr');
    vi.mocked(onPairingCompleted).mockResolvedValue(vi.fn());
    const wrapper = mountDialog();
    await wrapper
      .findAll('button')
      .find((button) => button.text().includes('QR-Code anzeigen'))!
      .trigger('click');
    await flushPromises();

    expect(wrapper.find('.pair-qr').attributes('src')).toBe('data:image/png;base64,qr');
    expect(wrapper.find('.pair-qr-mark img').attributes('src')).toBe('/icons/favicon-128x128.png');
    expect(wrapper.text()).toContain('Scanne diesen Code mit Iron Thread auf dem anderen Gerät');
    expect(wrapper.text()).not.toContain('ironthread://pair?');
    expect(wrapper.text()).not.toContain('192.168.1.2:1234');
    expect(wrapper.text()).not.toContain('private-fingerprint');
  });

  it('unlistens when the dialog is closed', async () => {
    const unlisten = vi.fn();
    vi.mocked(beginPairing).mockResolvedValue({
      payload: 'pair payload',
      fingerprint: 'fp',
      addr: 'addr',
    });
    vi.mocked(pairQrPng).mockResolvedValue('data:image/png;base64,qr');
    vi.mocked(onPairingCompleted).mockResolvedValue(unlisten);
    const wrapper = mountDialog();
    await wrapper
      .findAll('button')
      .find((button) => button.text().includes('QR-Code anzeigen'))!
      .trigger('click');
    await flushPromises();
    await wrapper
      .findAll('button')
      .find((button) => button.attributes('aria-label') === 'Schließen')
      ?.trigger('click');
    // Stub buttons do not forward attributes, so close by updating the dialog model.
    await wrapper.setProps({ modelValue: false });
    await flushPromises();
    expect(unlisten).toHaveBeenCalledOnce();
  });
});
