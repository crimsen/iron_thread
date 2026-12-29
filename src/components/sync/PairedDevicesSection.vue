<template>
  <q-card class="glass border-radius-all q-mt-md" flat>
    <q-card-section class="row items-center justify-between q-gutter-sm">
      <div class="text-subtitle1 text-weight-bold">{{ t('settings.pairedDevices.title') }}</div>
      <q-btn
        class="glass-btn glass-bg-primary glass-text border-radius-all"
        :label="t('common.add')"
        icon="add"
        no-caps
        :disable="loading"
        @click="dialogOpen = true"
      />
    </q-card-section>
    <q-card-section class="q-pt-none">
      <div
        v-if="loading && devices.length === 0"
        class="row items-center q-gutter-sm"
        role="status"
      >
        <q-spinner size="20px" />
        <span>{{ t('common.loading') }}</span>
      </div>
      <div v-else-if="devices.length === 0" class="field-caption">
        {{ t('settings.pairedDevices.empty') }}
      </div>
      <q-list v-else separator>
        <q-item v-for="device in devices" :key="device.deviceId" class="paired-device-item">
          <q-item-section class="paired-device-info">
            <q-item-label class="row items-center q-gutter-sm">
              <span>{{ deviceTitle(device) }}</span>
              <span
                v-if="!syncStatuses.has(device.deviceId) && onlineDeviceIds.has(device.deviceId)"
                class="online-status"
                role="status"
                :aria-label="t('settings.pairedDevices.online')"
              >
                <span class="online-dot" aria-hidden="true" />
                {{ t('settings.pairedDevices.online') }}
              </span>
            </q-item-label>
            <q-item-label v-if="deviceCaption(device)" caption class="paired-id">{{
              deviceCaption(device)
            }}</q-item-label>
            <div v-if="!device.confirmed" class="sync-status" role="status">
              {{ t('settings.pairedDevices.pending') }}
            </div>
            <div
              v-else-if="statusText(device.deviceId)"
              class="sync-status"
              role="status"
              aria-live="polite"
            >
              <q-spinner
                v-if="syncStatuses.get(device.deviceId)?.state === 'running'"
                size="16px"
                class="q-mr-xs"
              />
              {{ statusText(device.deviceId) }}
            </div>
            <div class="device-actions row items-center q-gutter-xs">
              <q-btn
                class="glass-btn glass-text border-radius-all"
                no-caps
                icon="sync"
                :label="syncActionLabel(device.deviceId)"
                :aria-label="syncActionLabel(device.deviceId)"
                :loading="syncingDeviceIds.has(device.deviceId)"
                :disable="loading || !device.confirmed || syncingDeviceIds.has(device.deviceId)"
                @click="syncDeviceNow(device.deviceId)"
              />
              <q-btn
                flat
                round
                icon="edit"
                :aria-label="t('settings.pairedDevices.rename')"
                :disable="loading || syncingDeviceIds.has(device.deviceId)"
                @click="
                  renameTarget = device;
                  renameValue = device.name || '';
                "
              />
              <q-btn
                flat
                round
                icon="delete_outline"
                :aria-label="t('settings.pairedDevices.remove')"
                :disable="loading || syncingDeviceIds.has(device.deviceId)"
                @click="removeTarget = device"
              />
            </div>
          </q-item-section>
        </q-item>
      </q-list>
      <div v-if="unpairedPeers.length" class="discovered-peers q-mt-md">
        <div class="text-subtitle2">{{ t('settings.pairedDevices.discoveredTitle') }}</div>
        <div class="field-caption q-mt-xs">{{ t('settings.pairedDevices.discoveredHint') }}</div>
        <q-list class="q-mt-sm">
          <q-item v-for="peer in unpairedPeers" :key="peer.deviceId">
            <q-item-section>
              <q-item-label>{{ peer.name || peer.addr || peer.deviceId }}</q-item-label>
            </q-item-section>
          </q-item>
        </q-list>
      </div>
    </q-card-section>
    <PairDialog v-model="dialogOpen" @paired="loadDevices" />
    <q-dialog v-model="confirmOpen">
      <q-card class="glass border-radius-all">
        <q-card-section class="text-subtitle1 text-weight-bold">
          {{ t('settings.pairedDevices.removeTitle') }}
        </q-card-section>
        <q-card-section>{{
          t('settings.pairedDevices.removePrompt', {
            name: removeTarget ? deviceTitle(removeTarget) : '',
          })
        }}</q-card-section>
        <q-card-actions align="right">
          <q-btn
            class="glass-btn glass-text border-radius-all"
            no-caps
            :label="t('common.cancel')"
            @click="confirmOpen = false"
          />
          <q-btn
            class="glass-btn glass-bg-negative glass-text border-radius-all"
            no-caps
            :label="t('settings.pairedDevices.remove')"
            :loading="removing"
            @click="removeDevice"
          />
        </q-card-actions>
      </q-card>
    </q-dialog>
    <q-dialog v-model="renameOpen">
      <q-card
        class="glass border-radius-all"
        role="dialog"
        aria-modal="true"
        aria-labelledby="rename-title"
      >
        <q-card-section id="rename-title" class="text-subtitle1 text-weight-bold">{{
          t('settings.pairedDevices.renameTitle')
        }}</q-card-section>
        <q-card-section>
          <div class="q-mb-sm">{{ t('settings.pairedDevices.renamePrompt') }}</div>
          <q-input
            v-model="renameValue"
            outlined
            dense
            autofocus
            :aria-label="t('settings.pairedDevices.renameTitle')"
          />
        </q-card-section>
        <q-card-actions align="right">
          <q-btn
            class="glass-btn glass-text border-radius-all"
            no-caps
            :label="t('common.cancel')"
            @click="renameOpen = false"
          />
          <q-btn
            class="glass-btn glass-bg-primary glass-text border-radius-all"
            no-caps
            :label="t('common.save')"
            :loading="renaming"
            @click="saveDeviceName"
          />
        </q-card-actions>
      </q-card>
    </q-dialog>
  </q-card>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { Notify } from 'quasar';
import { useI18n } from 'vue-i18n';
import {
  discoverPeers,
  listPairedDevices,
  onPairingCompleted,
  onSyncStatus,
  renameDevice,
  syncDevice,
  syncStatus,
  unpair,
  type DeviceSyncStatus,
  type DiscoveredDevice,
  type PairedDevice,
} from 'src/api/sync';
import PairDialog from './PairDialog.vue';

const { t } = useI18n();
const platformName = (platform: string | null) => {
  switch (platform) {
    case 'ios':
      return t('settings.pairedDevices.platformNames.ios');
    case 'android':
      return t('settings.pairedDevices.platformNames.android');
    case 'linux':
      return t('settings.pairedDevices.platformNames.linux');
    case 'macos':
      return t('settings.pairedDevices.platformNames.macos');
    case 'windows':
      return t('settings.pairedDevices.platformNames.windows');
    default:
      return '';
  }
};
const deviceTitle = (device: PairedDevice) =>
  device.name?.trim() || platformName(device.platform) || t('settings.pairedDevices.unknownDevice');
const deviceCaption = (device: PairedDevice) =>
  device.name?.trim()
    ? platformName(device.platform)
    : platformName(device.platform)
      ? ''
      : `${device.deviceId.slice(0, 8)}…`;
const devices = ref<PairedDevice[]>([]);
const peers = ref<DiscoveredDevice[]>([]);
const syncStatuses = ref(new Map<string, DeviceSyncStatus>());
const onlineDeviceIds = computed(
  () => new Set(peers.value.filter((peer) => peer.paired).map((peer) => peer.deviceId)),
);
const unpairedPeers = computed(() => peers.value.filter((peer) => !peer.paired));
const loading = ref(true);
const removing = ref(false);
const renaming = ref(false);
const renameTarget = ref<PairedDevice | null>(null);
const renameValue = ref('');
const renameOpen = computed({
  get: () => renameTarget.value !== null,
  set: (open: boolean) => {
    if (!open) renameTarget.value = null;
  },
});
const syncingDeviceIds = ref(new Set<string>());
const dialogOpen = ref(false);
const removeTarget = ref<PairedDevice | null>(null);
const confirmOpen = computed({
  get: () => removeTarget.value !== null,
  set: (open: boolean) => {
    if (!open) removeTarget.value = null;
  },
});

let discoveryTimer: ReturnType<typeof setInterval> | undefined;
let devicesTimer: ReturnType<typeof setInterval> | undefined;
let unlistenSyncStatus: (() => void) | undefined;
let unlistenPairing: (() => void) | undefined;
let stopped = false;
const applySyncStatus = (status: DeviceSyncStatus) => {
  syncStatuses.value = new Map(syncStatuses.value).set(status.deviceId, status);
};
const syncActionLabel = (deviceId: string) =>
  t(
    syncStatuses.value.get(deviceId)?.state === 'incomplete'
      ? 'settings.pairedDevices.syncRetry'
      : 'settings.pairedDevices.syncNow',
  );
const incompleteText = (pending = 0) =>
  pending > 0
    ? t('settings.pairedDevices.syncPendingFiles', pending)
    : t('settings.pairedDevices.syncIncomplete');
const statusText = (deviceId: string) => {
  const status = syncStatuses.value.get(deviceId);
  if (!status || status.state === 'idle') return '';
  if (status.state === 'running') return t('settings.pairedDevices.syncing');
  if (status.state === 'offline') return t('settings.pairedDevices.stateOffline');
  if (status.state === 'blocked') return t('settings.pairedDevices.syncBlockedTitle');
  if (status.state === 'error') return t('settings.pairedDevices.syncErrorTitle');
  if (status.state === 'incomplete') return incompleteText(status.pendingMedia);
  if (status.state === 'ok') {
    if (status.lastSyncedAt === null) return t('settings.pairedDevices.neverSynced');
    const minutes = Math.max(0, Math.floor((Date.now() - status.lastSyncedAt) / 60000));
    const elapsed =
      minutes < 60
        ? t('settings.pairedDevices.minutesAgo', { count: minutes })
        : t('settings.pairedDevices.hoursAgo', { count: Math.floor(minutes / 60) });
    const result =
      status.applied > 0 || status.sent > 0
        ? t('settings.pairedDevices.syncedChanges')
        : t('settings.pairedDevices.upToDate');
    return `${result} · ${elapsed}`;
  }
  return '';
};
const discover = async () => {
  try {
    peers.value = (await discoverPeers()) ?? [];
  } catch {
    // Discovery is best-effort; retain the last successful result.
  }
};

const loadDevices = async () => {
  try {
    const updated = (await listPairedDevices()) ?? [];
    if (JSON.stringify(updated) !== JSON.stringify(devices.value)) devices.value = updated;
  } catch {
    Notify.create({ type: 'negative', message: t('settings.pairedDevices.loadFailed') });
  } finally {
    loading.value = false;
  }
};

const saveDeviceName = async () => {
  if (!renameTarget.value || renaming.value) return;
  renaming.value = true;
  try {
    await renameDevice(renameTarget.value.deviceId, renameValue.value.trim());
    renameTarget.value = null;
    await loadDevices();
  } catch {
    Notify.create({ type: 'negative', message: t('settings.pairedDevices.renameFailed') });
  } finally {
    renaming.value = false;
  }
};

const syncDeviceNow = async (deviceId: string) => {
  if (syncingDeviceIds.value.has(deviceId)) return;
  syncingDeviceIds.value = new Set(syncingDeviceIds.value).add(deviceId);
  try {
    const report = await syncDevice(deviceId);
    if (report.blocked !== null) {
      Notify.create({ type: 'warning', message: t('settings.pairedDevices.syncBlocked') });
    } else if (report.pendingMedia > 0) {
      Notify.create({ type: 'warning', message: incompleteText(report.pendingMedia) });
    } else {
      Notify.create({
        type: 'positive',
        message:
          report.applied > 0 || report.sent > 0
            ? t('settings.pairedDevices.syncedChanges')
            : t('settings.pairedDevices.upToDate'),
      });
    }
  } catch {
    Notify.create({
      type: 'negative',
      message: t('settings.pairedDevices.syncFailed'),
    });
  } finally {
    const next = new Set(syncingDeviceIds.value);
    next.delete(deviceId);
    syncingDeviceIds.value = next;
    await Promise.all([loadDevices(), discover()]);
  }
};

const removeDevice = async () => {
  if (!removeTarget.value || removing.value) return;
  removing.value = true;
  try {
    await unpair(removeTarget.value.deviceId);
    removeTarget.value = null;
    await loadDevices();
  } catch {
    Notify.create({ type: 'negative', message: t('settings.pairedDevices.removeFailed') });
  } finally {
    removing.value = false;
  }
};

onMounted(() => {
  void (async () => {
    try {
      const stopSyncStatus = await onSyncStatus(applySyncStatus);
      if (stopped) stopSyncStatus();
      else unlistenSyncStatus = stopSyncStatus;
      const stopPairing = await onPairingCompleted(() => void loadDevices());
      if (stopped) stopPairing();
      else unlistenPairing = stopPairing;
      (await syncStatus()).forEach(applySyncStatus);
    } catch {
      // Status reporting is best-effort; device discovery and manual sync remain available.
    }
  })();
  void loadDevices();
  void discover();
  discoveryTimer = setInterval(() => void discover(), 4000);
  devicesTimer = setInterval(() => void loadDevices(), 5000);
});
onUnmounted(() => {
  stopped = true;
  if (discoveryTimer) clearInterval(discoveryTimer);
  if (devicesTimer) clearInterval(devicesTimer);
  unlistenSyncStatus?.();
  unlistenPairing?.();
});
</script>

<style scoped lang="scss">
.paired-id {
  overflow-wrap: anywhere;
  word-break: normal;
}
.paired-device-item {
  display: flex;
  flex-direction: column;
  align-items: stretch;
}
.paired-device-info {
  min-width: 0;
  width: 100%;
}
.device-actions {
  justify-content: flex-end;
  margin-top: 8px;
}
.online-status {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  color: var(--it-text-muted);
  font-size: 0.75rem;
  font-weight: 400;
}
.online-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--it-nav-active-text);
}
.discovered-peers {
  border-top: 1px solid var(--it-border-soft);
  padding-top: 16px;
}
.sync-status {
  color: var(--it-text-muted);
  font-size: 0.875rem;
  margin-top: 4px;
}
</style>
