import { mount, flushPromises } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { acceptPairing, beginPairing, pairQrPng } from 'src/api/sync';
import { Notify } from 'quasar';
import type * as Quasar from 'quasar';
import PairDialog from '../PairDialog.vue';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

vi.mock('src/api/sync', () => ({
  beginPairing: vi.fn(),
  pairQrPng: vi.fn(),
  acceptPairing: vi.fn(),
}));

vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<typeof Quasar>()),
  Notify: { create: vi.fn() },
}));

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
    expect(Notify.create).toHaveBeenCalledWith(expect.objectContaining({ type: 'positive' }));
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
});
