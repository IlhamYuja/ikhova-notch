import { listen } from '@tauri-apps/api/event';
import { load, newId, save } from './store';

export type Repeat = 'once' | 'daily' | 'weekly';

/** Disimpan di store `reminders`; Rust membaca `id`, `title`, `at`, `done`. */
export interface Reminder {
  id: string;
  title: string;
  /** "HH:MM" */
  time: string;
  repeat: Repeat;
  /** Hari dalam seminggu untuk pengulangan mingguan (0 = Minggu). */
  weekday: number;
  /** Kejadian berikutnya (ms sejak epoch). */
  at: number;
  done: boolean;
}

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

/** Waktu kejadian berikutnya setelah `after`, berdasarkan jam dan pengulangan. */
export function nextOccurrence(time: string, repeat: Repeat, weekday: number, after: number, onceDate?: Date): number {
  const [h, m] = time.split(':').map(Number);
  if (repeat === 'once') {
    const d = onceDate ? new Date(onceDate) : new Date(after);
    d.setHours(h, m, 0, 0);
    return d.getTime();
  }
  const d = new Date(after);
  d.setHours(h, m, 0, 0);
  let t = d.getTime();
  if (repeat === 'daily') {
    while (t <= after) t += DAY;
    return t;
  }
  // mingguan
  const shift = (weekday - d.getDay() + 7) % 7;
  t += shift * DAY;
  while (t <= after) t += 7 * DAY;
  return t;
}

class RemindersStore {
  list = $state<Reminder[]>([]);
  /** Pengingat yang sedang berbunyi (dari event Rust). */
  due = $state<Reminder | null>(null);
  loaded = false;

  async init() {
    if (this.loaded) return;
    this.loaded = true;
    this.list = await load<Reminder[]>('reminders', []);
    await listen<Reminder>('reminder-due', (e) => {
      const r = this.list.find((x) => x.id === e.payload.id && !x.done);
      if (r) this.due = r;
    }).catch(() => {});
  }

  private persist() {
    this.list.sort((a, b) => Number(a.done) - Number(b.done) || a.at - b.at);
    save('reminders', JSON.parse(JSON.stringify(this.list)));
  }

  add(title: string, time: string, repeat: Repeat, date?: Date) {
    const base = date ?? new Date();
    const weekday = base.getDay();
    let at = nextOccurrence(time, repeat, weekday, Date.now() - MINUTE, repeat === 'once' ? base : undefined);
    // "Sekali" dengan jam yang sudah lewat hari ini → besok.
    if (repeat === 'once' && !date && at <= Date.now()) at += DAY;
    this.list.push({ id: newId(), title: title.trim(), time, repeat, weekday, at, done: false });
    this.persist();
  }

  remove(id: string) {
    this.list = this.list.filter((r) => r.id !== id);
    if (this.due?.id === id) this.due = null;
    this.persist();
  }

  /** Selesai: sekali → ditandai selesai; berulang → dijadwalkan ke kejadian berikutnya. */
  complete(id: string) {
    const r = this.list.find((x) => x.id === id);
    if (r) {
      if (r.repeat === 'once') r.done = true;
      else r.at = nextOccurrence(r.time, r.repeat, r.weekday, Date.now());
    }
    if (this.due?.id === id) this.due = null;
    this.persist();
  }

  snooze(id: string, minutes: number) {
    const r = this.list.find((x) => x.id === id);
    if (r) r.at = Date.now() + minutes * MINUTE;
    if (this.due?.id === id) this.due = null;
    this.persist();
  }

  /** Pengingat terdekat dalam `withinMs` ke depan (untuk hitung mundur di island). */
  upcoming(now: number, withinMs = 15 * MINUTE): Reminder | null {
    return this.list.find((r) => !r.done && r.at > now && r.at - now <= withinMs) ?? null;
  }
}

export const reminders = new RemindersStore();

export function repeatLabel(r: Reminder): string {
  if (r.repeat === 'daily') return 'Setiap hari';
  if (r.repeat === 'weekly') {
    return 'Setiap ' + new Date(2026, 0, 4 + r.weekday).toLocaleDateString('id-ID', { weekday: 'long' });
  }
  return new Date(r.at).toLocaleDateString('id-ID', { weekday: 'short', day: 'numeric', month: 'short' });
}

/** 754000 → "13 mnt", 40000 → "< 1 mnt" */
export function minutesLeft(ms: number): string {
  const m = Math.ceil(ms / MINUTE);
  return ms < MINUTE ? '< 1 mnt' : `${m} mnt`;
}
