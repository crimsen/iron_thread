import { invoke } from '@tauri-apps/api/core';

export interface PairedDevice {
  deviceId: string;
  name: string | null;
  fingerprint: string | null;
  sas: string | null;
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
}

export const listPairedDevices = (): Promise<PairedDevice[]> =>
  invoke<PairedDevice[]>('list_paired_devices');
export const discoverPeers = (): Promise<DiscoveredDevice[]> =>
  invoke<DiscoveredDevice[]>('discover_peers');
export const unpair = (deviceId: string): Promise<void> => invoke('unpair', { deviceId });
export const beginPairing = (): Promise<PairSession> => invoke<PairSession>('pair_begin');
export const pairQrPng = (payload: string): Promise<string> =>
  invoke<string>('pair_qr_png', { payload });
export const acceptPairing = (code: string): Promise<PairedDevice> =>
  invoke<PairedDevice>('pair_accept', { code });
export const decodeQr = (path: string): Promise<string | null> =>
  invoke<string | null>('decode_qr', { path });
export const syncDevice = (deviceId: string): Promise<SessionReport> =>
  invoke<SessionReport>('sync_device', { deviceId });
