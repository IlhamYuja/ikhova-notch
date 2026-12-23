import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

/** Sama dengan struct di src-tauri/src/modules/weather.rs. */
export interface Place {
  name: string;
  detail: string;
  latitude: number;
  longitude: number;
}

export interface Day {
  date: string;
  code: number;
  max: number;
  min: number;
  rainChance: number | null;
}

export interface WeatherState {
  place: Place;
  temperature: number;
  feelsLike: number;
  humidity: number | null;
  code: number;
  isDay: boolean;
  days: Day[];
  fetchedAt: number;
}

export const getWeather = () => invoke<WeatherState | null>('weather_get').catch(() => null);
export const getPlace = () => invoke<Place | null>('weather_place').catch(() => null);
export const searchPlaces = (query: string) => invoke<Place[]>('weather_search', { query });
export const setPlace = (place: Place) => invoke<void>('weather_set_place', { place });
export const useDeviceLocation = () => invoke<Place>('weather_use_device_location');

export function onWeatherUpdate(cb: (w: WeatherState) => void): Promise<UnlistenFn> {
  return listen<WeatherState>('weather-update', (e) => cb(e.payload)).catch(() => () => {});
}

export type IconKind = 'sun' | 'moon' | 'partly' | 'partlyNight' | 'cloud' | 'fog' | 'drizzle' | 'rain' | 'snow' | 'storm';

/** Kode cuaca WMO → teks Indonesia + jenis ikon. https://open-meteo.com/en/docs */
export function describe(code: number, isDay = true): { text: string; icon: IconKind } {
  if (code === 0) return { text: 'Cerah', icon: isDay ? 'sun' : 'moon' };
  if (code === 1) return { text: 'Cerah berawan', icon: isDay ? 'partly' : 'partlyNight' };
  if (code === 2) return { text: 'Berawan', icon: isDay ? 'partly' : 'partlyNight' };
  if (code === 3) return { text: 'Mendung', icon: 'cloud' };
  if (code === 45 || code === 48) return { text: 'Berkabut', icon: 'fog' };
  if (code >= 51 && code <= 57) return { text: 'Gerimis', icon: 'drizzle' };
  if ((code >= 61 && code <= 67) || (code >= 80 && code <= 82)) {
    return { text: code === 65 || code === 82 ? 'Hujan lebat' : 'Hujan', icon: 'rain' };
  }
  if ((code >= 71 && code <= 77) || code === 85 || code === 86) return { text: 'Salju', icon: 'snow' };
  if (code >= 95) return { text: 'Badai petir', icon: 'storm' };
  return { text: 'Berawan', icon: 'cloud' };
}

/** "2026-12-23" → "Sel"; hari ini → "Hari ini". */
export function dayLabel(date: string, index: number): string {
  if (index === 0) return 'Hari ini';
  const [y, m, d] = date.split('-').map(Number);
  return new Date(y, m - 1, d).toLocaleDateString('id-ID', { weekday: 'short' });
}

export const round = (n: number) => (Number.isFinite(n) ? Math.round(n) : '–');
