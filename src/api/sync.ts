import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface PairingCompleted {
  deviceId: string;
  name: string | null;
  platform: string | null;
  sas: string;
  /** Zertifikat der Gegenseite (bindet die spätere Freigabe). */
  fingerprint: string;
  /** Kennung des offenen Versuchs (`device.pending_since`); `null` = nichts offen. */
  pendingSince: number | null;
}

export const onPairingCompleted = (callback: (pairing: PairingCompleted) => void) =>
  listen<PairingCompleted>('pairing-completed', (event) => callback(event.payload));

export interface PairedDevice {
  deviceId: string;
  name: string | null;
  platform: string | null;
  fingerprint: string | null;
  sas: string | null;
  /** `false`, solange der SAS noch nicht bestätigt wurde. */
  confirmed: boolean;
  /** Kennung des offenen Versuchs (`device.pending_since`); `null` = nichts offen. */
  pendingSince: number | null;
}

export interface DiscoveredDevice {
  deviceId: string;
  fingerprint: string | null;
  addr: string;
  name: string | null;
  paired: boolean;
}

export interface PairSession {
  payload: string;
  fingerprint: string;
  addr: string;
}

export interface SessionReport {
  blocked: string | null;
  sent: number;
  applied: number;
  downloaded: number;
  uploaded: number;
  pendingMedia: number;
}

export interface DeviceSyncStatus {
  deviceId: string;
  state: 'idle' | 'running' | 'ok' | 'incomplete' | 'offline' | 'blocked' | 'error';
  pendingMedia?: number;
  lastSyncedAt: number | null;
  applied: number;
  sent: number;
  message: string | null;
}

export const syncStatus = (): Promise<DeviceSyncStatus[]> =>
  invoke<DeviceSyncStatus[]>('sync_status');
export const onSyncStatus = (callback: (status: DeviceSyncStatus) => void) =>
  listen<DeviceSyncStatus>('sync-status', (event) => callback(event.payload));
export const onDataChanged = (callback: () => void) => listen('data-changed', () => callback());

export const listPairedDevices = (): Promise<PairedDevice[]> =>
  invoke<PairedDevice[]>('list_paired_devices');
export const discoverPeers = (): Promise<DiscoveredDevice[]> =>
  invoke<DiscoveredDevice[]>('discover_peers');
export const unpair = (deviceId: string): Promise<void> => invoke('unpair', { deviceId });
export const renameDevice = (deviceId: string, name: string): Promise<void> =>
  invoke('rename_device', { deviceId, name });
export const beginPairing = (): Promise<PairSession> => invoke<PairSession>('pair_begin');
export const pairQrPng = (payload: string): Promise<string> =>
  invoke<string>('pair_qr_png', { payload });
export const acceptPairing = (code: string): Promise<PairedDevice> =>
  invoke<PairedDevice>('pair_accept', { code });
/** Bestätigen/Abbruch sind an Zertifikat **und** Versuchskennung gebunden. */
export const confirmPairing = (
  deviceId: string,
  fingerprint: string,
  pendingSince: number,
): Promise<void> => invoke('confirm_pairing', { deviceId, fingerprint, pendingSince });
export const cancelPairing = (
  deviceId: string,
  fingerprint: string,
  pendingSince: number,
): Promise<void> => invoke('cancel_pairing', { deviceId, fingerprint, pendingSince });
export const takePendingPairing = (): Promise<string | null> =>
  invoke<string | null>('take_pending_pairing');
export const onPairingDeeplink = (callback: (code: string) => void) =>
  listen<string>('pairing-deeplink', (event) => callback(event.payload));
export const decodeQr = (path: string): Promise<string | null> =>
  invoke<string | null>('decode_qr', { path });
export const syncDevice = (deviceId: string): Promise<SessionReport> =>
  invoke<SessionReport>('sync_device', { deviceId });
