import { mount, flushPromises } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type * as Quasar from 'quasar';
import { acceptPairing, onPairingDeeplink, takePendingPairing } from 'src/api/sync';
import PairingDeepLinkHandler from '../PairingDeepLinkHandler.vue';

vi.mock('src/api/sync', () => ({
  acceptPairing: vi.fn(),
  onPairingDeeplink: vi.fn(),
  takePendingPairing: vi.fn(),
}));

const notify = vi.fn();
vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<typeof Quasar>()),
  useQuasar: () => ({ notify }),
}));

const stubs = {
  'q-dialog': {
    props: ['modelValue'],
    template: '<div v-if="modelValue" role="dialog"><slot /></div>',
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
const unlisten = vi.fn();

describe('PairingDeepLinkHandler', () => {
  beforeEach(() => {
    emitLink = undefined;
    vi.mocked(takePendingPairing).mockReset().mockResolvedValue(null);
    vi.mocked(onPairingDeeplink).mockReset().mockImplementation(async (callback) => {
      emitLink = callback;
      return unlisten;
    });
    vi.mocked(acceptPairing).mockReset();
    notify.mockReset();
    unlisten.mockReset();
  });

  it('shows confirmation for a pending code and accepts only after confirmation', async () => {
    vi.mocked(takePendingPairing).mockResolvedValue('ironthread://pair?addr=10.0.0.2');
    vi.mocked(acceptPairing).mockResolvedValue({
      deviceId: 'd1',
      name: null,
      platform: null,
      fingerprint: null,
      sas: '482731',
    });
    const wrapper = mountHandler();
    await flushPromises();

    expect(wrapper.text()).toContain('Mit diesem Gerät koppeln?');
    expect(wrapper.text()).toContain('10.0.0.2');
    expect(acceptPairing).not.toHaveBeenCalled();
    await wrapper.findAll('button').find((button) => button.text() === 'Koppeln')!.trigger('click');
    await flushPromises();

    expect(acceptPairing).toHaveBeenCalledWith('ironthread://pair?addr=10.0.0.2');
    expect(wrapper.text()).toContain('482731');
    expect(wrapper.text()).toContain('Der Sicherheitscode muss auf beiden Geräten gleich sein');
    const confirmButton = wrapper.findAll('button').find((button) => button.text() === 'Code stimmt');
    expect(confirmButton).toBeDefined();
    await confirmButton!.trigger('click');
    expect(wrapper.find('[role="dialog"]').exists()).toBe(false);
  });

  it('discards the code when cancelled', async () => {
    vi.mocked(takePendingPairing).mockResolvedValue('ironthread://pair?addr=10.0.0.2');
    const wrapper = mountHandler();
    await flushPromises();
    await wrapper.findAll('button').find((button) => button.text() === 'Abbrechen')!.trigger('click');
    expect(acceptPairing).not.toHaveBeenCalled();
  });

  it('opens for a deep-link event and unsubscribes on unmount', async () => {
    const wrapper = mountHandler();
    await flushPromises();
    emitLink?.('ironthread://pair?addr=10.0.0.3');
    await flushPromises();
    expect(wrapper.text()).toContain('10.0.0.3');
    wrapper.unmount();
    expect(unlisten).toHaveBeenCalledOnce();
  });
});
