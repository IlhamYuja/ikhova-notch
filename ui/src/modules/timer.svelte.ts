/**
 * Timer, stopwatch, dan Pomodoro. Berbasis stempel waktu (bukan hitungan tick),
 * jadi tetap akurat walau WebView diperlambat saat island tertutup.
 */
export type TimerKind = 'timer' | 'stopwatch' | 'pomodoro';
export type Phase = 'fokus' | 'istirahat' | 'istirahat panjang';

const MIN = 60_000;
export const POMODORO = { focus: 25 * MIN, short: 5 * MIN, long: 15 * MIN, sessions: 4 };

class TimerStore {
  kind = $state<TimerKind | null>(null);
  running = $state(false);
  /** Total durasi fase ini (timer/pomodoro). */
  duration = $state(0);
  /** Waktu yang sudah berjalan sebelum jeda terakhir. */
  banked = $state(0);
  /** Stempel waktu saat mulai/lanjut (ms). */
  since = $state(0);
  phase = $state<Phase>('fokus');
  session = $state(1);
  laps = $state<number[]>([]);
  /** Dipanggil saat timer/fase selesai. */
  onFinish: ((label: string, next: string) => void) | null = null;

  elapsed(now: number): number {
    return this.banked + (this.running ? Math.max(0, now - this.since) : 0);
  }

  remaining(now: number): number {
    return Math.max(0, this.duration - this.elapsed(now));
  }

  /** 0..1 */
  progress(now: number): number {
    if (this.kind === 'stopwatch') return (this.elapsed(now) % MIN) / MIN;
    return this.duration > 0 ? Math.min(1, this.elapsed(now) / this.duration) : 0;
  }

  get active() {
    return this.kind !== null;
  }

  private begin(kind: TimerKind, duration: number) {
    this.kind = kind;
    this.duration = duration;
    this.banked = 0;
    this.since = Date.now();
    this.running = true;
  }

  startTimer(minutes: number) {
    this.begin('timer', minutes * MIN);
  }

  startStopwatch() {
    this.laps = [];
    this.begin('stopwatch', 0);
  }

  startPomodoro() {
    this.phase = 'fokus';
    this.session = 1;
    this.begin('pomodoro', POMODORO.focus);
  }

  pause() {
    if (!this.running) return;
    this.banked = this.elapsed(Date.now());
    this.running = false;
  }

  resume() {
    if (this.running || !this.kind) return;
    this.since = Date.now();
    this.running = true;
  }

  reset() {
    this.kind = null;
    this.running = false;
    this.banked = 0;
    this.duration = 0;
    this.laps = [];
  }

  lap(now: number) {
    if (this.kind === 'stopwatch') this.laps = [this.elapsed(now), ...this.laps].slice(0, 5);
  }

  /** Panggil berkala: menyelesaikan timer / berpindah fase Pomodoro. */
  check(now: number) {
    if (!this.running || this.kind === 'stopwatch' || this.remaining(now) > 0) return;
    if (this.kind === 'timer') {
      this.reset();
      this.onFinish?.('Waktu habis', 'Timer selesai');
      return;
    }
    // Pomodoro: fokus → istirahat → fokus berikutnya.
    if (this.phase === 'fokus') {
      const long = this.session >= POMODORO.sessions;
      this.phase = long ? 'istirahat panjang' : 'istirahat';
      this.begin('pomodoro', long ? POMODORO.long : POMODORO.short);
      this.onFinish?.('Fokus selesai', long ? 'Istirahat panjang 15 menit' : 'Istirahat 5 menit');
    } else if (this.phase === 'istirahat panjang') {
      this.reset();
      this.onFinish?.('Pomodoro selesai', `${POMODORO.sessions} sesi fokus tuntas`);
    } else {
      this.session += 1;
      this.phase = 'fokus';
      this.begin('pomodoro', POMODORO.focus);
      this.onFinish?.('Istirahat selesai', `Fokus sesi ${this.session} dari ${POMODORO.sessions}`);
    }
  }
}

export const timer = new TimerStore();

/** 1_104_000 → "18:24"; ≥ 1 jam → "1:02:03" */
export function clockText(ms: number): string {
  const total = Math.floor(ms / 1000);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const mm = h > 0 ? String(m).padStart(2, '0') : String(m);
  return `${h > 0 ? h + ':' : ''}${mm.padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}
