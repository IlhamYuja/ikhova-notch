import { invoke } from '@tauri-apps/api/core';

/** Tipe-tipe Fase 4; sama dengan struct di src-tauri/src/modules/*.rs. */
export interface Toast {
  id: number;
  app: string;
  title: string;
  body: string;
}

export interface PrivacyState {
  camera: string[];
  microphone: string[];
}

export interface NetworkState {
  connected: boolean;
  wifi: boolean;
  ssid: string | null;
}

export interface BluetoothEvent {
  name: string;
  connected: boolean;
  battery: number | null;
}

export interface BluetoothInfo {
  name: string;
  address: string;
  battery: number | null;
}

export const bluetoothDevices = () => invoke<BluetoothInfo[]>('bluetooth_devices').catch(() => [] as BluetoothInfo[]);

/** Baterai perangkat Bluetooth yang namanya muncul di nama perangkat audio,
 *  mis. "Headphones (soundcore R50i)" ↔ "soundcore R50i". */
export function batteryForOutput(output: string, devices: BluetoothInfo[]): number | null {
  const o = output.toLowerCase();
  const hit = devices.find((d) => d.battery !== null && d.name && o.includes(d.name.toLowerCase()));
  return hit?.battery ?? null;
}

export interface SysStats {
  cpu: number;
  ramUsed: number;
  ramTotal: number;
  down: number;
  up: number;
}

export type NotifStatus = 'allowed' | 'denied' | 'unspecified' | 'unavailable';

export const notificationsStatus = () => invoke<NotifStatus>('notifications_status').catch(() => 'unavailable' as NotifStatus);
export const notificationsEnabled = () => invoke<boolean>('notifications_enabled').catch(() => false);
export const notificationsEnable = () => invoke<NotifStatus>('notifications_enable');
export const notificationsDisable = () => invoke<void>('notifications_disable').catch(() => {});
export const privacyState = () => invoke<PrivacyState>('privacy_state').catch(() => ({ camera: [], microphone: [] }));
export const networkState = () => invoke<NetworkState>('network_state').catch(() => null);
export const sysStats = () => invoke<SysStats>('sysmon_stats').catch(() => null);

export function getLyrics(title: string, artist: string, album: string, durationMs: number) {
  return invoke<string | null>('lyrics_get', { title, artist, album, durationMs }).catch(() => null);
}

export interface LyricLine {
  at: number;
  text: string;
}

/** "[01:23.45] baris" → [{ at: 83450, text: "baris" }], diurutkan. */
export function parseLrc(lrc: string): LyricLine[] {
  const lines: LyricLine[] = [];
  for (const raw of lrc.split(/\r?\n/)) {
    const stamps = [...raw.matchAll(/\[(\d+):(\d+(?:\.\d+)?)\]/g)];
    if (!stamps.length) continue;
    const text = raw.replace(/\[[^\]]*\]/g, '').trim();
    for (const s of stamps) lines.push({ at: Math.round((Number(s[1]) * 60 + Number(s[2])) * 1000), text });
  }
  return lines.sort((a, b) => a.at - b.at);
}

/** Baris lirik yang sedang dinyanyikan pada `ms`. */
export function lineAt(lines: LyricLine[], ms: number): string {
  let current = '';
  for (const l of lines) {
    if (l.at > ms) break;
    current = l.text;
  }
  return current;
}

/** 1536000 → "1,5 MB/s" */
export function rate(bytesPerSec: number): string {
  if (bytesPerSec >= 1024 * 1024) return `${(bytesPerSec / 1024 / 1024).toFixed(1).replace('.', ',')} MB/s`;
  if (bytesPerSec >= 1024) return `${Math.round(bytesPerSec / 1024)} KB/s`;
  return `${Math.round(bytesPerSec)} B/s`;
}

export const gb = (bytes: number) => (bytes / 1024 ** 3).toFixed(1).replace('.', ',');
