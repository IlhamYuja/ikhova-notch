import { load, save } from './store';

/** Tema warna island: latar kapsul dan warna aksen (tombol aktif, slider, sorotan). */
export interface Theme {
  id: string;
  name: string;
  bg: string;
  tint: string;
  /** Tema terang: teks gelap di atas kapsul terang. */
  light?: boolean;
}

/** Warna teks per tema (gelap = default di CSS). */
export function textVars(t: Theme) {
  return t.light
    ? { fg: '#15171c', fg1: '#2b2f36', fg2: '#59606a', fg3: '#858b94', rgb: '0, 0, 0', onTint: '#ffffff' }
    : { fg: '#fff', fg1: '#d6d9de', fg2: '#aeb3bb', fg3: '#8b919a', rgb: '255, 255, 255', onTint: '#0b1220' };
}

/** Palet lembut: latar netral sedikit bernuansa, aksen pucat (tanpa warna mencolok). */
export const THEMES: Theme[] = [
  { id: 'hitam', name: 'Onyx', bg: 'rgba(12, 12, 14, 0.97)', tint: '#a8c7fa' },
  { id: 'grafit', name: 'Grafit', bg: 'rgba(38, 40, 44, 0.96)', tint: '#b9c4d4' },
  { id: 'mica', name: 'Mica', bg: 'rgba(30, 32, 36, 0.82)', tint: '#a8c7fa' },
  { id: 'batu', name: 'Batu', bg: 'rgba(27, 32, 39, 0.97)', tint: '#9fb6ca' },
  { id: 'sage', name: 'Sage', bg: 'rgba(27, 33, 29, 0.97)', tint: '#a9c4a6' },
  { id: 'mocha', name: 'Mocha', bg: 'rgba(38, 32, 28, 0.97)', tint: '#d4bca4' },
  { id: 'lavender', name: 'Lavender', bg: 'rgba(33, 29, 38, 0.97)', tint: '#c4b6d8' },
  { id: 'terang', name: 'Terang', bg: 'rgba(246, 246, 248, 0.97)', tint: '#4a6a96', light: true },
  { id: 'kabut', name: 'Kabut', bg: 'rgba(233, 237, 242, 0.97)', tint: '#56708a', light: true },
  { id: 'krem', name: 'Krem', bg: 'rgba(247, 242, 233, 0.97)', tint: '#8c6d4f', light: true },
];

class ThemeStore {
  current = $state<Theme>(THEMES[0]);

  async init() {
    const id = await load<string>('theme', 'hitam');
    this.current = THEMES.find((t) => t.id === id) ?? THEMES[0];
  }

  set(id: string) {
    const t = THEMES.find((x) => x.id === id);
    if (!t) return;
    this.current = t;
    save('theme', id);
  }
}

export const theme = new ThemeStore();
