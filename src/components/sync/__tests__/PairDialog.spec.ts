import { mount, flushPromises } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import {
  acceptPairing,
  beginPairing,
  cancelPairing,
  confirmPairing,
  onPairingCompleted,
  pairQrPng,
  type PairedDevice,
  type PairingCompleted,
} from 'src/api/sync';
import { Notify } from 'quasar';
import type * as Quasar from 'quasar';
import PairDialog from '../PairDialog.vue';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

vi.mock('src/api/sync', () => ({
  beginPairing: vi.fn(),
  pairQrPng: vi.fn(),
  acceptPairing: vi.fn(),
  onPairingCompleted: vi.fn(),
  confirmPairing: vi.fn(),
  cancelPairing: vi.fn(),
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

/** Erfolgreiche `pair_accept`-Antwort; Kennung des offenen Versuchs = 7. */
const pairedDevice = (overrides: Partial<PairedDevice> = {}): PairedDevice => ({
  deviceId: 'd1',
  name: null,
  platform: null,
  fingerprint: 'fp-peer',
  sas: '482731',
  confirmed: false,
  pendingSince: 7,
  ...overrides,
});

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
    vi.mocked(confirmPairing).mockReset().mockResolvedValue();
    vi.mocked(cancelPairing).mockReset().mockResolvedValue();
    vi.mocked(Notify.create).mockClear();
  });

  it('accepts a scanned pairing code', async () => {
    vi.mocked(invoke).mockResolvedValue('ironthread://pair?host=1.2.3.4');
    vi.mocked(acceptPairing).mockResolvedValue(pairedDevice());
    const wrapper = mountDialog();

    await clickScan(wrapper);

    expect(invoke).toHaveBeenCalledWith('plugin:qr-scan|scan');
    expect(acceptPairing).toHaveBeenCalledWith('ironthread://pair?host=1.2.3.4');
    expect(wrapper.text()).toContain('482731');
    expect(wrapper.text()).toContain('Code stimmt');
    expect(wrapper.emitted('paired')).toHaveLength(1);
  });

  it('confirms the pairing via the command before closing', async () => {
    vi.mocked(invoke).mockResolvedValue('ironthread://pair?host=1.2.3.4');
    vi.mocked(acceptPairing).mockResolvedValue(pairedDevice());
    const wrapper = mountDialog();
    await clickScan(wrapper);

    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Code stimmt')!
      .trigger('click');
    await flushPromises();

    expect(confirmPairing).toHaveBeenCalledWith('d1', 'fp-peer', 7);
    expect(cancelPairing).not.toHaveBeenCalled();
  });

  it('cancels the pending pairing when the dialog is closed', async () => {
    vi.mocked(invoke).mockResolvedValue('ironthread://pair?host=1.2.3.4');
    vi.mocked(acceptPairing).mockResolvedValue(pairedDevice());
    const wrapper = mountDialog();
    await clickScan(wrapper);

    await wrapper.setProps({ modelValue: false });
    await flushPromises();

    expect(cancelPairing).toHaveBeenCalledWith('d1', 'fp-peer', 7);
    expect(confirmPairing).not.toHaveBeenCalled();
  });

  it('aborting the SAS step cancels the pending pairing and closes the dialog', async () => {
    vi.mocked(invoke).mockResolvedValue('ironthread://pair?host=1.2.3.4');
    vi.mocked(acceptPairing).mockResolvedValue(pairedDevice());
    const wrapper = mountDialog();
    await clickScan(wrapper);
    expect(wrapper.text()).toContain('482731');

    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Abbrechen')!
      .trigger('click');
    await flushPromises();

    expect(cancelPairing).toHaveBeenCalledWith('d1', 'fp-peer', 7);
    expect(cancelPairing).toHaveBeenCalledTimes(1);
    expect(confirmPairing).not.toHaveBeenCalled();
    expect(wrapper.emitted('update:modelValue')?.at(-1)).toEqual([false]);
  });

  it('cancels nothing when the dialog is closed without pairing', async () => {
    const wrapper = mountDialog();

    await wrapper.setProps({ modelValue: false });
    await flushPromises();

    expect(cancelPairing).not.toHaveBeenCalled();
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

  it('refuses a pairing response without a fingerprint', async () => {
    vi.mocked(invoke).mockResolvedValue('ironthread://pair?host=1.2.3.4');
    vi.mocked(acceptPairing).mockResolvedValue(pairedDevice({ fingerprint: null }));
    const wrapper = mountDialog();

    await clickScan(wrapper);

    expect(wrapper.text()).toContain('Kopplung konnte nicht abgeschlossen werden');
    expect(wrapper.emitted('paired')).toBeUndefined();
    expect(confirmPairing).not.toHaveBeenCalled();
    expect(cancelPairing).not.toHaveBeenCalled();
  });

  it('discards a pairing that arrived after the dialog was closed', async () => {
    vi.mocked(invoke).mockResolvedValue('ironthread://pair?host=1.2.3.4');
    let accept: ((device: PairedDevice) => void) | undefined;
    vi.mocked(acceptPairing).mockReturnValue(
      new Promise((resolve) => {
        accept = resolve;
      }),
    );
    const wrapper = mountDialog();

    await clickScan(wrapper);
    await wrapper.setProps({ modelValue: false });
    await flushPromises();
    expect(cancelPairing).not.toHaveBeenCalled();

    // Die Antwort kommt erst nach dem Schließen an: Zeile sofort verwerfen.
    accept!(pairedDevice());
    await flushPromises();

    expect(cancelPairing).toHaveBeenCalledWith('d1', 'fp-peer', 7);
    expect(wrapper.emitted('paired')).toBeUndefined();
  });

  it('reports a failed cancel instead of pretending it was discarded', async () => {
    vi.mocked(invoke).mockResolvedValue('ironthread://pair?host=1.2.3.4');
    vi.mocked(acceptPairing).mockResolvedValue(pairedDevice());
    vi.mocked(cancelPairing).mockRejectedValue(new Error('nicht mehr offen'));
    const wrapper = mountDialog();
    await clickScan(wrapper);

    await wrapper.setProps({ modelValue: false });
    await flushPromises();

    expect(cancelPairing).toHaveBeenCalledWith('d1', 'fp-peer', 7);
    expect(Notify.create).toHaveBeenCalledWith({
      type: 'negative',
      message: 'Die Kopplung konnte nicht verworfen werden.',
    });
  });

  it('closes the QR display when pairing completes so the global SAS dialog can take over', async () => {
    let completed:
      | ((pairing: PairingCompleted) => void)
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

    completed?.({
      deviceId: 'd2',
      name: 'Nähgerät',
      platform: null,
      sas: '48-2731',
      fingerprint: 'fp-x',
      pendingSince: 33,
    });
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
