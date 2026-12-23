import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

// ---------------------------------------------------------------- kecerahan

/** Sama dengan struct di src-tauri/src/modules/brightness.rs. */
export interface Display {
  id: string;
  name: string;
  level: number;
}

export interface BrightnessEvent {
  id: string;
  level: number;
  own: boolean;
}

export function listDisplays(): Promise<Display[]> {
  return invoke<Display[]>('brightness_list').catch(() => []);
}

export const setBrightness = (id: string, level: number) =>
  invoke('brightness_set', { id, level }).catch(() => {});

export function onBrightnessUpdate(cb: (e: BrightnessEvent) => void): Promise<UnlistenFn> {
  return listen<BrightnessEvent>('brightness-update', (e) => cb(e.payload)).catch(() => () => {});
}

// ---------------------------------------------------------------- baterai

/** Sama dengan struct di src-tauri/src/modules/battery.rs. */
export interface BatteryState {
  present: boolean;
  percent: number;
  plugged: boolean;
  charging: boolean;
}

export function getBattery(): Promise<BatteryState | null> {
  return invoke<BatteryState>('battery_state').catch(() => null);
}

export function onBatteryUpdate(cb: (s: BatteryState) => void): Promise<UnlistenFn> {
  return listen<BatteryState>('battery-update', (e) => cb(e.payload)).catch(() => () => {});
}

/** Batas peringatan baterai lemah (PRD FR-SYS-02). */
export const LOW_BATTERY_LEVELS = [20, 10];

/**
 * Notifikasi apa yang perlu muncul saat status baterai berubah.
 * - 'plug'  : charger dicolok / dicabut
 * - 'low'   : persentase turun melewati 20% atau 10% saat tidak dicas
 */
export function batteryAlert(prev: BatteryState | null, next: BatteryState): 'plug' | 'low' | null {
  if (!next.present || !prev) return null;
  if (prev.plugged !== next.plugged) return 'plug';
  if (!next.plugged && LOW_BATTERY_LEVELS.some((t) => prev.percent > t && next.percent <= t)) return 'low';
  return null;
}

/** Salin teks ke clipboard lewat Rust (WebView tidak punya izin clipboard tulis). */
export const setText = (text: string) => invoke<void>('clipboard_set_text', { text }).catch(() => {});
