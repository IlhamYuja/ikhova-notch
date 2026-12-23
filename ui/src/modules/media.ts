import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

/** Sama dengan `MediaState` di src-tauri/src/modules/media.rs. */
export interface MediaState {
  hasSession: boolean;
  /** Sesi milik Ikhova Notch sendiri (pemutar lokal), diabaikan agar tidak dobel. */
  own?: boolean;
  title: string;
  artist: string;
  album: string;
  app: string;
  playing: boolean;
  positionMs: number;
  durationMs: number;
  cover: string | null;
  /** Aplikasi mengizinkan posisi digeser (YouTube, Spotify, ...). */
  canSeek?: boolean;
  canRepeat?: boolean;
  repeat?: 'off' | 'one' | 'all';
}

export const EMPTY_MEDIA: MediaState = {
  hasSession: false,
  title: '',
  artist: '',
  album: '',
  app: '',
  playing: false,
  positionMs: 0,
  durationMs: 0,
  cover: null,
};

export type MediaAction = 'toggle' | 'next' | 'previous';

export async function initialMedia(): Promise<MediaState> {
  try {
    return await invoke<MediaState>('media_state');
  } catch {
    return EMPTY_MEDIA;
  }
}

export function onMediaUpdate(cb: (s: MediaState) => void): Promise<UnlistenFn> {
  return listen<MediaState>('media-update', (e) => cb(e.payload)).catch(() => () => {});
}

export const mediaSeek = (positionMs: number) =>
  invoke<void>('media_seek', { positionMs: Math.max(0, Math.round(positionMs)) }).catch(() => {});
export const mediaSetRepeat = (mode: 'off' | 'one' | 'all') => invoke<void>('media_set_repeat', { mode }).catch(() => {});

export function mediaControl(action: MediaAction): Promise<void> {
  return invoke<void>('media_control', { action }).catch(() => {});
}

/** 83_000 → "1:23" */
export function formatMs(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${s.toString().padStart(2, '0')}`;
}
