import { mount, flushPromises } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type * as Quasar from 'quasar';
import {
  acceptPairing,
  cancelPairing,
  confirmPairing,
  onPairingCompleted,
  onPairingDeeplink,
  takePendingPairing,
  type PairingCompleted,
} from 'src/api/sync';
import PairingDeepLinkHandler from '../PairingDeepLinkHandler.vue';

vi.mock('src/api/sync', () => ({
  acceptPairing: vi.fn(),
  onPairingCompleted: vi.fn(),
  onPairingDeeplink: vi.fn(),
  takePendingPairing: vi.fn(),
  confirmPairing: vi.fn(),
  cancelPairing: vi.fn(),
}));

const notify = vi.fn();
vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<typeof Quasar>()),
  useQuasar: () => ({ notify }),
}));

const stubs = {
  'q-dialog': {
    props: ['modelValue'],
    emits: ['update:modelValue'],
    template:
      '<div v-if="modelValue" role="dialog"><slot /><button data-close @click="$emit(\'update:modelValue\', false)">x</button></div>',
  },
  'q-card': { template: '<div><slot /></div>' },
  'q-card-section': { template: '<div><slot /></div>' },
  'q-card-actions': { template: '<div><slot /></div>' },
  'q-btn': {
    props: ['label', 'disable', 'loading'],
    template: '<button :disabled="disable || loading"><slot />{{ label }}</button>',
  },
};

const mountHandler = () => mount(PairingDeepLinkHandler, { global: { stubs } });
let emitLink: ((code: string) => void) | undefined;
let emitCompleted: ((pairing: PairingCompleted) => void) | undefined;
const unlisten = vi.fn();

describe('PairingDeepLinkHandler', () => {
  beforeEach(() => {
    emitLink = undefined;
    emitCompleted = undefined;
    vi.mocked(takePendingPairing).mockReset().mockResolvedValue(null);
    vi.mocked(onPairingDeeplink)
      .mockReset()
      .mockImplementation(async (callback) => {
        emitLink = callback;
        return unlisten;
      });
    vi.mocked(onPairingCompleted)
      .mockReset()
      .mockImplementation(async (callback) => {
        emitCompleted = callback;
        return unlisten;
      });
    vi.mocked(acceptPairing).mockReset();
    vi.mocked(confirmPairing).mockReset().mockResolvedValue();
    vi.mocked(cancelPairing).mockReset().mockResolvedValue();
    notify.mockReset();
    unlisten.mockReset();
  });

  it('hides the network address and accepts only after confirmation', async () => {
    vi.mocked(takePendingPairing).mockResolvedValue('ironthread://pair?addr=10.0.0.2');
    vi.mocked(acceptPairing).mockResolvedValue({
      deviceId: 'd1',
      name: null,
      platform: null,
      fingerprint: 'fp-callee',
      sas: '482731',
      confirmed: false,
      pendingSince: 11,
    });
    const wrapper = mountHandler();
    await flushPromises();

    expect(wrapper.text()).toContain('Mit diesem Gerät koppeln?');
    expect(wrapper.text()).not.toContain('10.0.0.2');
    expect(acceptPairing).not.toHaveBeenCalled();
    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Koppeln')!
      .trigger('click');
    await flushPromises();

    expect(acceptPairing).toHaveBeenCalledWith('ironthread://pair?addr=10.0.0.2');
    expect(wrapper.text()).toContain('482731');
    expect(wrapper.text()).toContain('Der Sicherheitscode muss auf beiden Geräten gleich sein');
    const confirmButton = wrapper
      .findAll('button')
      .find((button) => button.text() === 'Code stimmt');
    expect(confirmButton).toBeDefined();
    await confirmButton!.trigger('click');
    await flushPromises();
    expect(confirmPairing).toHaveBeenCalledWith('d1', 'fp-callee', 11);
    expect(wrapper.find('[role="dialog"]').exists()).toBe(false);
  });

  it('discards the code when cancelled', async () => {
    vi.mocked(takePendingPairing).mockResolvedValue('ironthread://pair?addr=10.0.0.2');
    const wrapper = mountHandler();
    await flushPromises();
    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Abbrechen')!
      .trigger('click');
    expect(acceptPairing).not.toHaveBeenCalled();
    expect(cancelPairing).not.toHaveBeenCalled();
  });

  it('opens for a deep-link event and unsubscribes on unmount', async () => {
    const wrapper = mountHandler();
    await flushPromises();
    emitLink?.('ironthread://pair?addr=10.0.0.3');
    await flushPromises();
    expect(wrapper.text()).not.toContain('10.0.0.3');
    wrapper.unmount();
    expect(unlisten).toHaveBeenCalledTimes(2);
  });

  it('shows the announcer SAS without an open PairDialog and closes after confirmation', async () => {
    const wrapper = mountHandler();
    await flushPromises();
    emitCompleted?.({
      deviceId: 'd2',
      name: 'Nähgerät',
      platform: 'android',
      sas: '482731',
      fingerprint: 'fp-announcer',
      pendingSince: 22,
    });
    await flushPromises();

    expect(wrapper.text()).toContain('Nähgerät');
    expect(wrapper.text()).toContain('482731');
    expect(wrapper.text()).toContain('Der Sicherheitscode muss auf beiden Geräten gleich sein');
    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Code stimmt')!
      .trigger('click');
    await flushPromises();
    expect(confirmPairing).toHaveBeenCalledWith('d2', 'fp-announcer', 22);
    expect(cancelPairing).not.toHaveBeenCalled();
    expect(wrapper.find('[role="dialog"]').exists()).toBe(false);
  });

  it('cancels the pending pairing when discarded', async () => {
    const wrapper = mountHandler();
    await flushPromises();
    emitCompleted?.({
      deviceId: 'd2',
      name: 'Nähgerät',
      platform: 'android',
      sas: '482731',
      fingerprint: 'fp-announcer',
      pendingSince: 22,
    });
    await flushPromises();

    await wrapper.get('[data-close]').trigger('click');
    await flushPromises();

    expect(cancelPairing).toHaveBeenCalledWith('d2', 'fp-announcer', 22);
    expect(confirmPairing).not.toHaveBeenCalled();
  });

  it('reports a failed discard instead of pretending it was cancelled', async () => {
    vi.mocked(cancelPairing).mockRejectedValue(new Error('nicht mehr offen'));
    const wrapper = mountHandler();
    await flushPromises();
    emitCompleted?.({
      deviceId: 'd2',
      name: 'Nähgerät',
      platform: 'android',
      sas: '482731',
      fingerprint: 'fp-announcer',
      pendingSince: 22,
    });
    await flushPromises();

    await wrapper.get('[data-close]').trigger('click');
    await flushPromises();

    expect(cancelPairing).toHaveBeenCalledWith('d2', 'fp-announcer', 22);
    expect(notify).toHaveBeenCalledWith({
      type: 'negative',
      message: 'Die Kopplung konnte nicht verworfen werden.',
    });
  });

  it('keeps one SAS dialog when another pairing dialog is already open', async () => {
    const wrapper = mountHandler();
    await flushPromises();
    emitLink?.('ironthread://pair?addr=10.0.0.3');
    emitCompleted?.({
      deviceId: 'd2',
      name: 'Nähgerät',
      platform: 'android',
      sas: '482731',
      fingerprint: 'fp-announcer',
      pendingSince: 22,
    });
    await flushPromises();

    expect(wrapper.findAll('.pairing-request')).toHaveLength(1);
    expect(wrapper.text()).toContain('482731');
  });
});
