import { mount } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import PairedDevicesSection from '../PairedDevicesSection.vue';
import { discoverPeers, listPairedDevices, unpair } from 'src/api/sync';

vi.mock('src/api/sync', () => ({
  listPairedDevices: vi.fn(),
  discoverPeers: vi.fn(),
  unpair: vi.fn(),
}));

vi.mock('../PairDialog.vue', () => ({
  default: { template: '<div class="pair-dialog-stub" />' },
}));

const stubs = {
  'q-card': { template: '<div><slot /></div>' },
  'q-card-section': { template: '<div><slot /></div>' },
  'q-btn': {
    props: ['label', 'ariaLabel'],
    template: '<button :aria-label="ariaLabel" @click="$emit(\'click\')">{{ label }}<slot /></button>',
  },
  'q-list': { template: '<div><slot /></div>' },
  'q-item': { template: '<div><slot /></div>' },
  'q-item-section': { template: '<div><slot /></div>' },
  'q-item-label': { template: '<div><slot /></div>' },
  'q-dialog': { template: '<div><slot /></div>' },
  'q-card-actions': { template: '<div><slot /></div>' },
  'q-spinner': true,
};

describe('PairedDevicesSection', () => {
  beforeEach(() => {
    vi.mocked(discoverPeers).mockResolvedValue([]);
    vi.mocked(listPairedDevices).mockResolvedValue([
      { deviceId: 'device-1', name: 'Nähgerät', fingerprint: null, sas: '482731' },
    ]);
    vi.mocked(unpair).mockResolvedValue();
  });

  it('shows online paired and discovered unpaired devices', async () => {
    vi.mocked(discoverPeers).mockResolvedValue([
      { deviceId: 'device-1', fingerprint: null, addr: '192.168.1.4:9000', name: 'Nähgerät', paired: true },
      { deviceId: 'device-2', fingerprint: null, addr: '192.168.1.5:9000', name: null, paired: false },
    ]);
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain('Im Netzwerk gefunden'));
    expect(wrapper.text()).toContain('Online');
    expect(wrapper.text()).toContain('192.168.1.5:9000');
    wrapper.unmount();
  });

  it('renders paired devices from the API', async () => {
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain('Nähgerät'));
    expect(wrapper.text()).toContain('482731');
    expect(listPairedDevices).toHaveBeenCalledOnce();
  });

  it('opens the two-choice pairing dialog from Add', async () => {
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(listPairedDevices).toHaveBeenCalled());
    await wrapper.get('button').trigger('click');
    expect(wrapper.find('.pair-dialog-stub').exists()).toBe(true);
  });

  it('unpairs a device only after confirmation', async () => {
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain('Nähgerät'));
    const removeButton = wrapper.findAll('button').find((button) => button.attributes('aria-label'));
    expect(removeButton).toBeDefined();
    await removeButton!.trigger('click');
    expect(unpair).not.toHaveBeenCalled();
    await wrapper.findAll('button').find((button) => button.text() === 'Entfernen')!.trigger('click');
    await vi.waitFor(() => expect(unpair).toHaveBeenCalledWith('device-1'));
  });
});
