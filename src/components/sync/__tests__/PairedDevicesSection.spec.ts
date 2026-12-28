import { mount } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import PairedDevicesSection from '../PairedDevicesSection.vue';
import { listPairedDevices, unpair } from 'src/api/sync';

vi.mock('src/api/sync', () => ({
  listPairedDevices: vi.fn(),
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
    vi.mocked(listPairedDevices).mockResolvedValue([
      { deviceId: 'device-1', name: 'Nähgerät', fingerprint: null, sas: '482731' },
    ]);
    vi.mocked(unpair).mockResolvedValue();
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
