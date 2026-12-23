import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { load, save } from './store';

/** Sama dengan struct di src-tauri/src/modules/music.rs. */
export interface Track {
  path: string;
  title: string;
  artist: string;
  album: string;
  durationMs: number;
  folder: string;
  /** Alamat stream (radio/podcast). Kosong = file lokal di `path`. */
  url?: string;
  /** Gambar dari internet (logo stasiun, sampul podcast). */
  cover?: string;
  /** Siaran langsung: tanpa durasi, tidak bisa digeser. */
  live?: boolean;
}

export interface MusicFolder {
  path: string;
  name: string;
  count: number;
}

export interface Library {
  folders: MusicFolder[];
  tracks: Track[];
}

export type LoopMode = 'off' | 'all' | 'one';

export const thumbnail = (path: string, size = 160) =>
  invoke<string | null>('file_thumbnail', { path, size }).catch(() => null);

/**
 * Pemutar musik lokal. Audio diputar oleh elemen <audio> WebView2 (codec bawaan Edge:
 * MP3, AAC/M4A, FLAC, WAV, OGG/Opus), file dibaca lewat protokol `asset:`.
 * Tombol media keyboard ditangani lewat Media Session API.
 */
class Player {
  library = $state<Library | null>(null);
  loading = $state(false);
  error = $state('');

  queue = $state<Track[]>([]);
  /** Urutan putar (indeks ke `queue`), diacak bila shuffle aktif. */
  private order: number[] = [];
  private at = -1;
  current = $state<Track | null>(null);
  playing = $state(false);
  positionMs = $state(0);
  durationMs = $state(0);
  cover = $state<string | null>(null);

  loop = $state<LoopMode>('all');
  shuffle = $state(false);
  favorites = $state<string[]>([]);

  private audio: HTMLAudioElement | null = null;
  private started = false;

  async init() {
    if (this.started) return;
    this.started = true;
    const saved = await load<{ loop: LoopMode; shuffle: boolean }>('player', { loop: 'all', shuffle: false });
    this.loop = saved.loop;
    this.shuffle = saved.shuffle;
    this.favorites = await load<string[]>('music-favorites', []);
  }

  async loadLibrary(force = false) {
    if (this.loading || (this.library && !force)) return;
    this.loading = true;
    this.error = '';
    try {
      this.library = await invoke<Library>('music_library');
    } catch (e) {
      this.error = String(e);
    } finally {
      this.loading = false;
    }
  }

  async addFolder() {
    const lib = await invoke<Library | null>('music_add_folder').catch((e) => {
      this.error = String(e);
      return null;
    });
    if (lib) this.library = lib;
  }

  async removeFolder(path: string) {
    this.library = await invoke<Library>('music_remove_folder', { path }).catch(() => this.library);
  }

  isFavorite(path: string) {
    return this.favorites.includes(path);
  }

  toggleFavorite(path: string) {
    this.favorites = this.isFavorite(path) ? this.favorites.filter((p) => p !== path) : [path, ...this.favorites];
    save('music-favorites', [...this.favorites]);
  }

  // ------------------------------------------------------------ pemutaran

  /** Putar daftar `tracks` mulai dari `start` (atau acak bila `start` tidak diberikan dan shuffle aktif). */
  playList(tracks: Track[], start?: number) {
    if (!tracks.length) return;
    this.queue = [...tracks];
    this.buildOrder(start ?? (this.shuffle ? Math.floor(Math.random() * tracks.length) : 0));
    this.at = 0;
    this.playCurrent();
  }

  toggle() {
    const a = this.audio;
    if (!a || !this.current) return;
    if (a.paused) a.play().catch((e) => (this.error = String(e)));
    else a.pause();
  }

  next(auto = false) {
    if (!this.order.length) return;
    if (auto && this.loop === 'one') {
      this.seek(0);
      this.audio?.play().catch(() => {});
      return;
    }
    if (this.at + 1 < this.order.length) this.at += 1;
    else if (this.loop === 'all' || !auto) {
      if (this.shuffle) this.buildOrder(-1);
      this.at = 0;
    } else {
      // Akhir daftar tanpa pengulangan: berhenti di lagu terakhir.
      this.playing = false;
      return;
    }
    this.playCurrent();
  }

  previous() {
    if (!this.order.length) return;
    // Seperti pemutar di ponsel: lewat 3 detik → ulang lagu ini dulu.
    if (this.positionMs > 3000) {
      this.seek(0);
      return;
    }
    this.at = this.at > 0 ? this.at - 1 : this.order.length - 1;
    this.playCurrent();
  }

  seek(ms: number) {
    if (!this.audio) return;
    const clamped = Math.max(0, Math.min(ms, this.durationMs || ms));
    this.audio.currentTime = clamped / 1000;
    this.positionMs = clamped;
  }

  /** Maju/mundur relatif, mis. ±10 detik. */
  skipBy(ms: number) {
    this.seek(this.positionMs + ms);
  }

  setLoop(mode: LoopMode) {
    this.loop = mode;
    this.saveSettings();
  }

  cycleLoop() {
    this.setLoop(this.loop === 'off' ? 'all' : this.loop === 'all' ? 'one' : 'off');
  }

  toggleShuffle() {
    this.shuffle = !this.shuffle;
    if (this.queue.length && this.at >= 0) {
      const playingIndex = this.order[this.at];
      this.buildOrder(playingIndex);
      this.at = 0;
    }
    this.saveSettings();
  }

  /** Hentikan dan kosongkan pemutar (island kembali ke media aplikasi lain / jam). */
  stop() {
    this.audio?.pause();
    this.audio?.removeAttribute('src');
    this.audio?.load();
    this.current = null;
    this.playing = false;
    this.positionMs = 0;
    this.cover = null;
    if ('mediaSession' in navigator) navigator.mediaSession.metadata = null;
  }

  private saveSettings() {
    save('player', { loop: this.loop, shuffle: this.shuffle });
  }

  /** Urutan putar dengan `first` di depan; sisanya berurutan atau diacak. */
  private buildOrder(first: number) {
    const all = this.queue.map((_, i) => i);
    let rest = all.filter((i) => i !== first);
    if (this.shuffle) {
      for (let i = rest.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [rest[i], rest[j]] = [rest[j], rest[i]];
      }
    }
    this.order = first >= 0 ? [first, ...rest] : rest;
  }

  private element(): HTMLAudioElement {
    if (this.audio) return this.audio;
    const a = new Audio();
    a.preload = 'auto';
    a.addEventListener('play', () => (this.playing = true));
    a.addEventListener('pause', () => (this.playing = false));
    a.addEventListener('timeupdate', () => (this.positionMs = Math.round(a.currentTime * 1000)));
    a.addEventListener('loadedmetadata', () => {
      if (Number.isFinite(a.duration)) this.durationMs = Math.round(a.duration * 1000);
    });
    a.addEventListener('ended', () => this.next(true));
    a.addEventListener('error', () => {
      this.error = `Tidak bisa memutar ${this.current?.title ?? 'file ini'}`;
      // Lewati file rusak/format tidak didukung, tapi jangan berputar tanpa henti.
      if (this.queue.length > 1) setTimeout(() => this.next(true), 800);
    });
    if ('mediaSession' in navigator) {
      const ms = navigator.mediaSession;
      ms.setActionHandler('play', () => this.toggle());
      ms.setActionHandler('pause', () => this.toggle());
      ms.setActionHandler('nexttrack', () => this.next());
      ms.setActionHandler('previoustrack', () => this.previous());
      ms.setActionHandler('seekto', (d) => d.seekTime !== undefined && this.seek(d.seekTime * 1000));
    }
    this.audio = a;
    return a;
  }

  private playCurrent() {
    const track = this.queue[this.order[this.at]];
    if (!track) return;
    const a = this.element();
    this.error = '';
    this.current = track;
    this.positionMs = 0;
    this.durationMs = track.durationMs;
    this.cover = null;
    a.src = track.url ?? convertFileSrc(track.path);
    a.play().catch((e) => (this.error = String(e)));
    const coverReady = track.url ? Promise.resolve(track.cover ?? null) : thumbnail(track.path, 200);
    coverReady.then((c) => {
      if (this.current?.path !== track.path) return;
      this.cover = c;
      if ('mediaSession' in navigator) {
        navigator.mediaSession.metadata = new MediaMetadata({
          title: track.title,
          artist: track.artist,
          album: track.album,
          artwork: c ? [{ src: c, sizes: '200x200', type: 'image/png' }] : [],
        });
      }
    });
  }
}

export const player = new Player();
