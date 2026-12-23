import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

/** Sama dengan struct di src-tauri/src/modules/clipboard.rs. */
export interface ClipItem {
  id: number;
  kind: 'text' | 'image';
  text: string;
  width: number;
  height: number;
  pinned: boolean;
  at: number;
}

export const listClips = () => invoke<ClipItem[]>('clipboard_list').catch(() => [] as ClipItem[]);
export const previewClip = (id: number) => invoke<string | null>('clipboard_preview', { id }).catch(() => null);
export const copyClip = (id: number) => invoke<void>('clipboard_copy', { id });
export const pinClip = (id: number, pinned: boolean) => invoke<void>('clipboard_pin', { id, pinned }).catch(() => {});
export const deleteClip = (id: number) => invoke<void>('clipboard_delete', { id }).catch(() => {});
export const clearClips = () => invoke<void>('clipboard_clear').catch(() => {});

export function onClipboardUpdate(cb: (items: ClipItem[]) => void): Promise<UnlistenFn> {
  return listen<ClipItem[]>('clipboard-update', (e) => cb(e.payload)).catch(() => () => {});
}

/** "baru saja", "3 mnt", "2 jam" */
export function ago(at: number, now = Date.now()): string {
  const s = Math.max(0, Math.floor((now - at) / 1000));
  if (s < 45) return 'baru saja';
  const m = Math.round(s / 60);
  if (m < 60) return `${m} mnt`;
  return `${Math.round(m / 60)} jam`;
}
