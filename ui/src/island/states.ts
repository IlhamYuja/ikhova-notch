/**
 * Tampilan island.
 * - idle / musik dipilih otomatis dari status media.
 * - volume: notifikasi sementara saat volume berubah.
 * - expanded: panel penuh dengan tab; tingginya mengikuti isi tab.
 */
export type IslandMode =
  | 'idle'
  | 'musik'
  | 'volume'
  | 'brightness'
  | 'battery'
  | 'lowBattery'
  | 'reminder'
  | 'upcoming'
  | 'timer'
  | 'timerDone'
  | 'recording'
  | 'meeting'
  | 'result'
  | 'drop'
  | 'notif'
  | 'device'
  | 'privacy'
  | 'expanded';

export interface Size {
  w: number;
  h: number;
}

/** Ukuran kapsul per state, dalam piksel CSS (skala 100%). Sumber: PRD + desain. */
export const SIZES: Record<IslandMode, Size> = {
  idle: { w: 168, h: 36 },
  musik: { w: 300, h: 36 },
  volume: { w: 340, h: 56 },
  brightness: { w: 340, h: 56 },
  battery: { w: 300, h: 36 },
  lowBattery: { w: 360, h: 56 },
  reminder: { w: 440, h: 132 },
  upcoming: { w: 300, h: 36 },
  timer: { w: 220, h: 36 },
  timerDone: { w: 340, h: 56 },
  recording: { w: 230, h: 36 },
  meeting: { w: 250, h: 36 },
  result: { w: 420, h: 72 },
  drop: { w: 360, h: 64 },
  notif: { w: 400, h: 64 },
  device: { w: 300, h: 36 },
  privacy: { w: 320, h: 36 },
  expanded: { w: 520, h: 280 },
};

/** Ruang di sekitar isi tab: padding atas + bar ikon + garis + jarak + padding bawah. */
export const PANEL_CHROME = 12 + 30 + 10 + 1 + 14 + 18;

/** Tinggi jendela saat panel tertutup (cukup untuk semua state kecil). */
export const WINDOW_BASE_H = 420;
/** Ruang di bawah kapsul di dalam jendela (bayangan di bawah island). */
export const WINDOW_PAD = 40;

/** Batas tinggi panel: mengikuti isi tab, tetapi tidak melebihi layar.
 *  Bila isinya lebih panjang lagi, isi panel bisa di-scroll. */
export function panelMaxH(): number {
  const avail = typeof screen !== 'undefined' ? screen.availHeight : 800;
  return Math.max(WINDOW_BASE_H - WINDOW_PAD, Math.min(900, avail - WINDOW_PAD - 24));
}

/** Gelembung kedua (timer saat musik diputar): diameter + jarak dari kapsul. */
export const BUBBLE = 36;
export const BUBBLE_GAP = 8;

/** Kapsul kecil berisi titik kamera/mikrofon di sebelah kanan island. */
export const DOTS_W = 30;
export const DOTS_GAP = 6;

/** Sudut selalu membulat penuh, maksimal 44 px untuk panel besar. */
export function radiusFor(size: Size): number {
  return Math.min(size.h / 2, 44);
}

/** Lebar jendela Tauri (harus sama dengan tauri.conf.json) dan jarak kapsul dari atas. */
export const WINDOW_WIDTH = 560;
export const TOP_GAP = 0;

/** Kotak kapsul di dalam jendela, untuk klik-tembus di sisi Rust. */
export function hitRect(size: Size) {
  return { x: (WINDOW_WIDTH - size.w) / 2, y: TOP_GAP, w: size.w, h: size.h };
}
