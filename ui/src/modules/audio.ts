import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

/** Sama dengan struct di src-tauri/src/modules/audio.rs. */
export interface VolumeState {
  level: number;
  muted: boolean;
  /** true bila perubahan dibuat oleh Ikhova Notch sendiri. */
  own: boolean;
}

export interface AppSession {
  pid: number;
  name: string;
  level: number;
  muted: boolean;
}

export interface OutputDevice {
  id: string;
  name: string;
  isDefault: boolean;
}

export interface MixerState {
  master: VolumeState;
  micMuted: boolean | null;
  micLevel: number | null;
  sessions: AppSession[];
  devices: OutputDevice[];
  inputs: OutputDevice[];
}

export function getVolume(): Promise<VolumeState | null> {
  return invoke<VolumeState>('audio_get').catch(() => null);
}

export function onVolumeUpdate(cb: (s: VolumeState) => void): Promise<UnlistenFn> {
  return listen<VolumeState>('volume-update', (e) => cb(e.payload)).catch(() => () => {});
}

export function getMixer(): Promise<MixerState | null> {
  return invoke<MixerState>('audio_mixer').catch(() => null);
}

export const setVolume = (level: number) => invoke('audio_set_volume', { level }).catch(() => {});
export const setMute = (muted: boolean) => invoke('audio_set_mute', { muted }).catch(() => {});
export const setOutput = (id: string) => invoke('audio_set_output', { id });
export const setMicVolume = (level: number) => invoke('audio_set_mic_volume', { level }).catch(() => {});
export const setMicMute = (muted: boolean) => invoke('audio_set_mic_mute', { muted }).catch(() => {});
export const setSession = (pid: number, change: { level?: number; muted?: boolean }) =>
  invoke('audio_set_session', { pid, level: change.level ?? null, muted: change.muted ?? null }).catch(() => {});

/**
 * Batasi frekuensi panggilan (mis. saat slider digeser): paling sering sekali per `ms`,
 * dan nilai terakhir selalu terkirim.
 */
export function throttle<T extends unknown[]>(fn: (...args: T) => void, ms = 40) {
  let last = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending: T | undefined;
  return (...args: T) => {
    pending = args;
    const wait = last + ms - Date.now();
    if (wait <= 0) {
      last = Date.now();
      fn(...args);
      pending = undefined;
    } else if (!timer) {
      timer = setTimeout(() => {
        timer = undefined;
        last = Date.now();
        if (pending) fn(...pending);
        pending = undefined;
      }, wait);
    }
  };
}
