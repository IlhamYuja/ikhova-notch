import { invoke } from '@tauri-apps/api/core';

/** Baca data tersimpan (lihat src-tauri/src/modules/store.rs). `fallback` bila belum ada. */
export async function load<T>(key: string, fallback: T): Promise<T> {
  try {
    const value = await invoke<T | null>('store_get', { key });
    return value ?? fallback;
  } catch {
    return fallback;
  }
}

export function save<T>(key: string, value: T): Promise<void> {
  return invoke<void>('store_set', { key, value }).catch(() => {});
}

/** Simpan dengan jeda: banyak perubahan beruntun (mengetik) hanya ditulis sekali. */
export function debouncedSaver<T>(key: string, ms = 400) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  return (value: T) => {
    clearTimeout(timer);
    // Salin dulu: proxy $state Svelte tidak bisa dikirim lewat IPC.
    const snapshot = JSON.parse(JSON.stringify(value)) as T;
    timer = setTimeout(() => save(key, snapshot), ms);
  };
}

export const newId = () => `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 7)}`;
