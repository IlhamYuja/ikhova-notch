import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

/** Sama dengan struct di src-tauri/src/modules/meeting.rs. */
export interface Line {
  at: number;
  text: string;
  /** Terjemahan langsung (opsional, diisi frontend). */
  translated?: string;
}

interface MeetingState {
  installed: boolean;
  downloading: boolean;
  recording: boolean;
  startedAt: number;
  lines: Line[];
  error: string | null;
}

export interface Translation {
  text: string;
  source: string;
  engine: string;
}

export const translate = (text: string, to: string, from = 'auto') => invoke<Translation>('translate_text', { text, from, to });

class MeetingStore {
  installed = $state(false);
  downloading = $state(false);
  recording = $state(false);
  startedAt = $state(0);
  lines = $state<Line[]>([]);
  /** Kalimat yang sedang diucapkan (belum dikunci), diperbarui ±tiap detik. */
  partial = $state<Line | null>(null);
  error = $state('');
  progress = $state<{ stage: string; done: number; total: number | null } | null>(null);
  /** Terjemahan langsung saat meeting: kode bahasa tujuan, kosong = mati. */
  liveTranslate = $state('');
  savedNote = $state<string | null>(null);
  private started = false;

  private apply(s: MeetingState) {
    this.installed = s.installed;
    this.downloading = s.downloading;
    this.recording = s.recording;
    this.startedAt = s.startedAt;
    this.error = s.error ?? '';
  }

  async init() {
    if (this.started) return;
    this.started = true;
    const s = await invoke<MeetingState>('meeting_state').catch(() => null);
    if (s) {
      this.apply(s);
      this.lines = s.lines;
    }
    listen<MeetingState>('meeting-state', (e) => this.apply(e.payload)).catch(() => {});
    listen<{ stage: string; done: number; total: number | null }>('meeting-download', (e) => (this.progress = e.payload)).catch(() => {});
    listen<Line | null>('meeting-partial', (e) => (this.partial = this.recording ? e.payload : null)).catch(() => {});
    listen<Line>('meeting-text', async (e) => {
      const line: Line = { ...e.payload };
      this.partial = null;
      this.lines = [...this.lines, line];
      if (this.liveTranslate) {
        const t = await translate(line.text, this.liveTranslate).catch(() => null);
        if (t) {
          const i = this.lines.findIndex((l) => l.at === line.at && l.text === line.text);
          if (i >= 0) this.lines[i] = { ...this.lines[i], translated: t.text };
        }
      }
    }).catch(() => {});
  }

  async install() {
    this.error = '';
    this.progress = null;
    await invoke('meeting_install').catch((e) => (this.error = String(e)));
    this.progress = null;
  }

  async start(source: string, language: string) {
    this.error = '';
    this.savedNote = null;
    this.lines = [];
    this.partial = null;
    await invoke('meeting_start', { source, language }).catch((e) => (this.error = String(e)));
  }

  async stop() {
    this.partial = null;
    this.savedNote = await invoke<string | null>('meeting_stop').catch((e) => {
      this.error = String(e);
      return null;
    });
  }
}

export const meeting = new MeetingStore();

export const LANGUAGES: [string, string][] = [
  ['id', 'Indonesia'],
  ['en', 'Inggris'],
  ['ja', 'Jepang'],
  ['ko', 'Korea'],
  ['zh-CN', 'Mandarin'],
  ['ar', 'Arab'],
  ['ms', 'Melayu'],
  ['jv', 'Jawa'],
  ['su', 'Sunda'],
  ['fr', 'Prancis'],
  ['de', 'Jerman'],
  ['es', 'Spanyol'],
  ['nl', 'Belanda'],
  ['ru', 'Rusia'],
  ['th', 'Thai'],
  ['vi', 'Vietnam'],
  ['hi', 'Hindi'],
  ['tr', 'Turki'],
];
