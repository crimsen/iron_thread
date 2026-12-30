import { flushPromises, mount } from '@vue/test-utils';
import { nextTick } from 'vue';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import PairedDevicesSection from '../PairedDevicesSection.vue';
import {
  discoverPeers,
  listPairedDevices,
  onPairingCompleted,
  onSyncStatus,
  renameDevice,
  syncDevice,
  syncStatus,
  unpair,
} from 'src/api/sync';
import { Notify } from 'quasar';
import type * as Quasar from 'quasar';

vi.mock('src/api/sync', () => ({
  listPairedDevices: vi.fn(),
  discoverPeers: vi.fn(),
  unpair: vi.fn(),
  syncDevice: vi.fn(),
  syncStatus: vi.fn(),
  onSyncStatus: vi.fn(),
  onPairingCompleted: vi.fn(),
  renameDevice: vi.fn(),
}));

vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<typeof Quasar>()),
  Notify: { create: vi.fn() },
}));

vi.mock('../PairDialog.vue', () => ({
  default: { template: '<div class="pair-dialog-stub" />' },
}));

const stubs = {
  'q-card': { template: '<div><slot /></div>' },
  'q-card-section': { template: '<div><slot /></div>' },
  'q-btn': {
    props: ['label', 'ariaLabel', 'loading', 'disable'],
    template:
      '<button :aria-label="ariaLabel" :disabled="disable || loading" @click="$emit(\'click\')">{{ label }}<slot /></button>',
  },
  'q-list': { template: '<div><slot /></div>' },
  'q-item': { template: '<div><slot /></div>' },
  'q-item-section': { template: '<div><slot /></div>' },
  'q-item-label': { template: '<div><slot /></div>' },
  'q-dialog': { template: '<div><slot /></div>' },
  'q-card-actions': { template: '<div><slot /></div>' },
  'q-spinner': true,
  'q-input': {
    props: ['modelValue'],
    template:
      '<input :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
  },
};

describe('PairedDevicesSection', () => {
  beforeEach(() => {
    vi.mocked(syncStatus).mockResolvedValue([]);
    vi.mocked(onSyncStatus).mockResolvedValue(vi.fn());
    vi.mocked(onPairingCompleted).mockResolvedValue(vi.fn());
    vi.mocked(discoverPeers).mockResolvedValue([]);
    vi.mocked(listPairedDevices).mockResolvedValue([
      {
        deviceId: 'device-1',
        name: 'Nähgerät',
        platform: null,
        fingerprint: null,
        sas: '482731',
        pendingSince: null,
        confirmed: true,
      },
    ]);
    vi.mocked(unpair).mockResolvedValue();
    vi.mocked(renameDevice).mockResolvedValue();
    vi.mocked(syncDevice).mockResolvedValue({
      blocked: null,
      sent: 3,
      applied: 2,
      downloaded: 2,
      uploaded: 3,
      pendingMedia: 0,
    });
    vi.mocked(Notify.create).mockClear();
  });

  it('shows missing media as incomplete and offers a retry without a success toast', async () => {
    vi.mocked(syncStatus).mockResolvedValue([
      {
        deviceId: 'device-1',
        state: 'incomplete',
        lastSyncedAt: null,
        applied: 0,
        sent: 0,
        message: null,
        pendingMedia: 2,
      },
    ]);
    vi.mocked(syncDevice).mockResolvedValue({
      blocked: null,
      sent: 0,
      applied: 0,
      downloaded: 0,
      uploaded: 0,
      pendingMedia: 2,
    });
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain('2 Dateien fehlen noch'));
    await wrapper.get('[aria-label="Synchronisierung erneut versuchen"]').trigger('click');
    await vi.waitFor(() =>
      expect(Notify.create).toHaveBeenCalledWith({
        type: 'warning',
        message: '2 Dateien fehlen noch',
      }),
    );
    expect(Notify.create).not.toHaveBeenCalledWith(expect.objectContaining({ type: 'positive' }));
    wrapper.unmount();
  });

  it('shows online paired and discovered unpaired devices', async () => {
    vi.mocked(discoverPeers).mockResolvedValue([
      {
        deviceId: 'device-1',
        fingerprint: null,
        addr: '192.168.1.4:9000',
        name: 'Nähgerät',
        paired: true,
      },
      {
        deviceId: 'device-2',
        fingerprint: null,
        addr: '192.168.1.5:9000',
        name: null,
        paired: false,
      },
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
    expect(wrapper.text()).not.toContain('482731');
    const item = wrapper.get('.paired-device-item');
    expect(item.find('.paired-device-info').exists()).toBe(true);
    expect(
      item
        .find('.paired-device-info')
        .element.compareDocumentPosition(item.find('.device-actions').element) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    expect(listPairedDevices).toHaveBeenCalledOnce();
  });

  it('refreshes paired devices periodically', async () => {
    vi.useFakeTimers();
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await flushPromises();
    expect(listPairedDevices).toHaveBeenCalledOnce();
    await vi.advanceTimersByTimeAsync(5000);
    await flushPromises();
    expect(listPairedDevices).toHaveBeenCalledTimes(2);
    wrapper.unmount();
    vi.useRealTimers();
  });

  it('renames a device and reloads the device list', async () => {
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain('Nähgerät'));
    await wrapper.get('button[aria-label="Umbenennen"]').trigger('click');
    const input = wrapper.get('input');
    expect((input.element as HTMLInputElement).value).toBe('Nähgerät');
    await input.setValue('Nähzimmer');
    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Speichern')!
      .trigger('click');
    await vi.waitFor(() => expect(renameDevice).toHaveBeenCalledWith('device-1', 'Nähzimmer'));
    expect(listPairedDevices).toHaveBeenCalledTimes(2);
    wrapper.unmount();
  });

  it('shows the trimmed device name with its localized platform', async () => {
    vi.mocked(listPairedDevices).mockResolvedValue([
      {
        deviceId: '01a2bc12-3456-7890-abcd-ef0123456789',
        name: '  Mein iPhone  ',
        platform: 'ios',
        fingerprint: null,
        sas: null,
        pendingSince: null,
        confirmed: true,
      },
    ]);
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain('Mein iPhone'));
    const item = wrapper.get('.paired-device-item');
    expect(item.find('.paired-device-info').text()).toContain('Mein iPhone');
    expect(item.find('.paired-id').text()).toBe('iPhone');
    expect(item.text()).not.toContain('01a2bc12-3456-7890-abcd-ef0123456789');
    wrapper.unmount();
  });

  it('shows only the platform name when no device name is available', async () => {
    vi.mocked(listPairedDevices).mockResolvedValue([
      {
        deviceId: '01a2bc12-3456-7890-abcd-ef0123456789',
        name: null,
        platform: 'android',
        fingerprint: null,
        sas: null,
        pendingSince: null,
        confirmed: true,
      },
    ]);
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain('Android-Gerät'));
    expect(wrapper.find('.paired-id').exists()).toBe(false);
    expect(wrapper.text()).not.toContain('01a2bc12-3456-7890-abcd-ef0123456789');
    wrapper.unmount();
  });

  it('falls back to Gerät and a short ID when name and platform are missing', async () => {
    vi.mocked(listPairedDevices).mockResolvedValue([
      {
        deviceId: '01a2bc12-3456-7890-abcd-ef0123456789',
        name: '  ',
        platform: null,
        fingerprint: null,
        sas: null,
        pendingSince: null,
        confirmed: true,
      },
    ]);
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.get('.paired-device-item').text()).toContain('Gerät'));
    expect(wrapper.get('.paired-id').text()).toBe('01a2bc12…');
    expect(wrapper.get('.paired-device-item').text()).not.toContain(
      '01a2bc12-3456-7890-abcd-ef0123456789',
    );
    wrapper.unmount();
  });

  it('updates device status from events and unlistens on unmount', async () => {
    let update:
      | ((status: {
          deviceId: string;
          state: 'running' | 'ok';
          lastSyncedAt: number | null;
          applied: number;
          sent: number;
          message: string | null;
        }) => void)
      | undefined;
    const unlisten = vi.fn();
    vi.mocked(onSyncStatus).mockImplementation(async (callback) => {
      update = callback;
      return unlisten;
    });
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain('Nähgerät'));
    await vi.waitFor(() => expect(update).toBeDefined());
    update!({
      deviceId: 'device-1',
      state: 'running',
      lastSyncedAt: null,
      applied: 0,
      sent: 0,
      message: null,
    });
    await nextTick();
    expect(wrapper.text()).toContain('Wird synchronisiert');
    expect(wrapper.get('.sync-status').attributes('role')).toBe('status');
    expect(wrapper.get('.sync-status').attributes('aria-live')).toBe('polite');
    update!({
      deviceId: 'device-1',
      state: 'ok',
      lastSyncedAt: Date.now() - 120000,
      applied: 2,
      sent: 3,
      message: null,
    });
    await nextTick();
    expect(wrapper.text()).toContain('Änderungen übertragen · vor 2 Min.');
    expect(wrapper.text()).not.toContain('2 ·');
    update!({
      deviceId: 'device-1',
      state: 'ok',
      lastSyncedAt: Date.now() - 120000,
      applied: 0,
      sent: 0,
      message: null,
    });
    await nextTick();
    expect(wrapper.text()).toContain('Auf dem neuesten Stand · vor 2 Min.');
    wrapper.unmount();
    expect(unlisten).toHaveBeenCalledOnce();
  });

  it.each([
    ['offline', 'Offline'],
    ['blocked', 'Synchronisierung angehalten'],
    ['error', 'Synchronisierung fehlgeschlagen'],
  ] as const)('shows %s status', async (state, expected) => {
    const blockedDetail = 'database error: UNIQUE constraint failed: kind_of_fabric.name';
    vi.mocked(syncStatus).mockResolvedValue([
      {
        deviceId: 'device-1',
        state,
        lastSyncedAt: null,
        applied: 0,
        sent: 0,
        message:
          state === 'offline' ? null : state === 'blocked' ? blockedDetail : 'Verbindungsfehler',
      },
    ]);
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain(expected));
    expect(wrapper.get('.sync-status').attributes('role')).toBe('status');
    expect(wrapper.get('.sync-status').attributes('aria-live')).toBe('polite');
    if (state === 'blocked' || state === 'error')
      expect(wrapper.text()).not.toContain(blockedDetail);
    wrapper.unmount();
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
    const removeButton = wrapper.get('button[aria-label="Entfernen"]');
    expect(removeButton).toBeDefined();
    await removeButton.trigger('click');
    expect(unpair).not.toHaveBeenCalled();
    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Entfernen')!
      .trigger('click');
    await vi.waitFor(() => expect(unpair).toHaveBeenCalledWith('device-1'));
  });

  it('syncs the device and reports success without counts', async () => {
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain('Nähgerät'));
    await wrapper.get('button[aria-label="Jetzt synchronisieren"]').trigger('click');
    await vi.waitFor(() => expect(syncDevice).toHaveBeenCalledWith('device-1'));
    expect(Notify.create).toHaveBeenCalledWith(
      expect.objectContaining({
        type: 'positive',
        message: 'Änderungen übertragen',
      }),
    );
    wrapper.unmount();
  });

  it('reports blocked sync as a warning', async () => {
    vi.mocked(syncDevice).mockResolvedValue({
      blocked: 'Migrationsstand unterschiedlich',
      sent: 0,
      applied: 0,
      downloaded: 0,
      uploaded: 0,
      pendingMedia: 0,
    });
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain('Nähgerät'));
    await wrapper.get('button[aria-label="Jetzt synchronisieren"]').trigger('click');
    await vi.waitFor(() =>
      expect(Notify.create).toHaveBeenCalledWith(
        expect.objectContaining({
          type: 'warning',
          message: 'Synchronisierung angehalten',
        }),
      ),
    );
    wrapper.unmount();
  });

  it('shows a friendly error for a failed sync', async () => {
    vi.mocked(syncDevice).mockRejectedValue('Keine Adresse bekannt — Gerät im Netzwerk suchen');
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain('Nähgerät'));
    await wrapper.get('button[aria-label="Jetzt synchronisieren"]').trigger('click');
    await vi.waitFor(() =>
      expect(Notify.create).toHaveBeenCalledWith(
        expect.objectContaining({
          type: 'negative',
          message: 'Synchronisierung fehlgeschlagen.',
        }),
      ),
    );
    wrapper.unmount();
  });

  it('shows a pending pairing and disables syncing', async () => {
    vi.mocked(listPairedDevices).mockResolvedValue([
      {
        deviceId: 'device-1',
        name: 'Nähgerät',
        platform: null,
        fingerprint: null,
        sas: null,
        pendingSince: 42,
        confirmed: false,
      },
    ]);
    const wrapper = mount(PairedDevicesSection, { global: { stubs } });
    await vi.waitFor(() => expect(wrapper.text()).toContain('Kopplung noch nicht bestätigt'));
    const syncButton = wrapper.get('button[aria-label="Jetzt synchronisieren"]');
    expect((syncButton.element as HTMLButtonElement).disabled).toBe(true);
    wrapper.unmount();
  });
});
