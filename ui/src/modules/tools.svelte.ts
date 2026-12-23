import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { load, save } from './store';
import { listClips, previewClip, type ClipItem } from './clipboard';

// ---------------------------------------------------------------- tipe (sama dengan Rust)

export interface Shot {
  path: string;
  width: number;
  height: number;
  preview: string;
}

export interface RecordingState {
  active: boolean;
  startedAt: number;
  path: string | null;
  error: string | null;
  audio?: boolean;
}

export interface ShelfFile {
  path: string;
  name: string;
  ext: string;
  size: number;
  exists: boolean;
}

export interface WallpaperSettings {
  folder: string | null;
  source: 'folder' | 'bing';
  interval: 'off' | '30m' | '1h' | '1d';
  index: number;
  lastChange: number;
  current: string | null;
  perMonitor: boolean;
  schedule: boolean;
  dayImage: string | null;
  nightImage: string | null;
  dayStart: string;
  nightStart: string;
}

export interface WallpaperChange {
  source?: string;
  interval?: string;
  perMonitor?: boolean;
  schedule?: boolean;
  dayStart?: string;
  nightStart?: string;
}

/** Tangkapan terakhir (screenshot / rekaman), ditampilkan di tab Alat. */
export interface Capture {
  kind: 'image' | 'video';
  path: string | null;
  preview: string | null;
  at: number;
}

/** Hasil yang ditampilkan sebentar di island. */
export interface Result {
  kind: 'image' | 'video' | 'color';
  title: string;
  detail: string;
  preview: string | null;
  path: string | null;
  color?: string;
}

// ---------------------------------------------------------------- store

export type RecordAudio = 'none' | 'system' | 'both';

class ToolsStore {
  captures = $state<Capture[]>([]);
  colors = $state<string[]>([]);
  shelf = $state<ShelfFile[]>([]);
  recording = $state<RecordingState | null>(null);
  /** Hasil terbaru untuk island; App menampilkan lalu mengosongkannya. */
  result = $state<Result | null>(null);
  busy = $state(false);
  /** Suara rekaman layar: tanpa suara, suara sistem, atau suara sistem + mikrofon (disimpan). */
  recordAudio = $state<RecordAudio>('system');
  /** Menunggu hasil alat potong layar (ms), lewat riwayat clipboard. */
  private areaSince = 0;
  private started = false;

  async init() {
    if (this.started) return;
    this.started = true;
    this.captures = await load<Capture[]>('captures', []);
    this.colors = await load<string[]>('colors', []);
    // Versi lama menyimpan true/false.
    const saved = await load<RecordAudio | boolean>('record-audio', 'system');
    this.recordAudio = saved === true ? 'system' : saved === false ? 'none' : saved;
    const paths = await load<string[]>('shelf', []);
    if (paths.length) this.shelf = await describe(paths);
    invoke<boolean>('recording_active')
      .then((on) => on && (this.recording = { active: true, startedAt: Date.now(), path: null, error: null }))
      .catch(() => {});

    listen<RecordingState>('recording-update', (e) => {
      const s = e.payload;
      if (s.active) {
        this.recording = s;
        return;
      }
      this.recording = null;
      if (s.path && !s.error) {
        this.addCapture({ kind: 'video', path: s.path, preview: null, at: Date.now() });
        this.result = { kind: 'video', title: 'Rekaman disimpan', detail: fileName(s.path), preview: null, path: s.path };
      } else if (s.error) {
        this.result = { kind: 'video', title: 'Rekaman gagal', detail: s.error, preview: null, path: null };
      }
    }).catch(() => {});

    listen<{ hex: string }>('color-picked', (e) => {
      const hex = e.payload.hex;
      this.colors = [hex, ...this.colors.filter((c) => c !== hex)].slice(0, 10);
      save('colors', [...this.colors]);
      this.result = { kind: 'color', title: hex, detail: 'Kode warna disalin', preview: null, path: null, color: hex };
    }).catch(() => {});

    // Hasil alat potong layar masuk lewat clipboard: ambil gambar baru setelah alat dibuka.
    listen<ClipItem[]>('clipboard-update', async (e) => {
      if (!this.areaSince) return;
      const img = e.payload.find((c) => c.kind === 'image' && c.at >= this.areaSince);
      if (!img) return;
      this.areaSince = 0;
      const preview = await previewClip(img.id);
      this.addCapture({ kind: 'image', path: null, preview, at: Date.now() });
      this.result = { kind: 'image', title: 'Potongan layar disalin', detail: img.text, preview, path: null };
    }).catch(() => {});
  }

  setRecordAudio(mode: RecordAudio) {
    this.recordAudio = mode;
    save('record-audio', mode);
  }

  private addCapture(c: Capture) {
    this.captures = [c, ...this.captures].slice(0, 6);
    // Pratinjau besar tidak perlu disimpan ke disk.
    save('captures', this.captures.map((x) => ({ ...x, preview: x.preview && x.preview.length < 200_000 ? x.preview : null })));
  }

  async screenshot() {
    if (this.busy) return;
    this.busy = true;
    try {
      const shot = await invoke<Shot>('screenshot_full');
      this.addCapture({ kind: 'image', path: shot.path, preview: shot.preview, at: Date.now() });
      this.result = { kind: 'image', title: 'Screenshot disimpan', detail: `${shot.width} × ${shot.height} · disalin`, preview: shot.preview, path: shot.path };
    } catch (e) {
      this.result = { kind: 'image', title: 'Screenshot gagal', detail: String(e), preview: null, path: null };
    } finally {
      this.busy = false;
    }
  }

  async screenshotArea() {
    this.areaSince = Date.now();
    // Item clipboard yang sudah ada tidak dihitung.
    await listClips();
    invoke('screenshot_area').catch(() => (this.areaSince = 0));
  }

  async toggleRecording() {
    try {
      if (this.recording) await invoke('recording_stop');
      else this.recording = await invoke<RecordingState>('recording_start', { audio: this.recordAudio });
    } catch (e) {
      this.result = { kind: 'video', title: 'Rekam layar gagal', detail: String(e), preview: null, path: null };
    }
  }

  openPicker() {
    invoke('picker_open').catch(() => {});
  }

  // ---- shelf
  async addToShelf(paths: string[]) {
    const known = new Set(this.shelf.map((f) => f.path));
    const fresh = await describe(paths.filter((p) => !known.has(p)));
    this.shelf = [...fresh, ...this.shelf].slice(0, 24);
    save('shelf', this.shelf.map((f) => f.path));
  }

  removeFromShelf(path: string) {
    this.shelf = this.shelf.filter((f) => f.path !== path);
    save('shelf', this.shelf.map((f) => f.path));
  }

  clearShelf() {
    this.shelf = [];
    save('shelf', []);
  }
}

export const tools = new ToolsStore();

export function describe(paths: string[]): Promise<ShelfFile[]> {
  return invoke<ShelfFile[]>('shelf_describe', { paths }).catch(() => []);
}

export const openPath = (path: string) => invoke('shelf_open', { path }).catch(() => {});
export const revealPath = (path: string) => invoke('shelf_reveal', { path }).catch(() => {});
export const copyFiles = (paths: string[]) => invoke('shelf_copy', { paths });
export const dragOut = (paths: string[]) => invoke('shelf_drag_out', { paths }).catch(() => {});

export const wallpaperSettings = () => invoke<WallpaperSettings>('wallpaper_settings');
export const wallpaperUpdate = (change: WallpaperChange) => invoke<WallpaperSettings>('wallpaper_update', { change });
export const wallpaperPickImage = (which: 'day' | 'night') => invoke<WallpaperSettings>('wallpaper_pick_image', { which });
export const wallpaperMonitorCount = () => invoke<number>('wallpaper_monitor_count').catch(() => 1);
export const wallpaperPickFolder = () => invoke<string | null>('wallpaper_pick_folder');
export const wallpaperNext = () => invoke<string>('wallpaper_next');

export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** 1536000 → "1,5 MB" */
export function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1).replace('.', ',')} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
}

/** Warna kartu file per jenis (sesuai desain). */
export function extColor(ext: string): string {
  const map: Record<string, string> = {
    PDF: '#e5484d', PNG: '#2f9bd8', JPG: '#2f9bd8', JPEG: '#2f9bd8', WEBP: '#2f9bd8', GIF: '#2f9bd8',
    DOC: '#3e63dd', DOCX: '#3e63dd', XLS: '#30a46c', XLSX: '#30a46c', CSV: '#30a46c',
    PPT: '#e5763d', PPTX: '#e5763d', ZIP: '#8e8c99', RAR: '#8e8c99', '7Z': '#8e8c99',
    MP4: '#8e4ec6', MOV: '#8e4ec6', MP3: '#d6409f', WAV: '#d6409f', FOLDER: '#e2b93b',
  };
  return map[ext] ?? '#6e7681';
}
