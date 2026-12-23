import { invoke } from '@tauri-apps/api/core';

// ---------------------------------------------------------------- pusat kontrol (control.rs)

export interface ControlState {
  wifi: boolean | null;
  bluetooth: boolean | null;
  darkMode: boolean;
  hotspot: boolean | null;
  batterySaver: boolean;
  plugged: boolean;
}

export type ControlAction =
  | 'cast'
  | 'project'
  | 'lock'
  | 'nearby'
  | 'hotspot'
  | 'nightlight'
  | 'focus'
  | 'battery'
  | 'airplane'
  | 'display'
  | 'sound'
  | 'settings';

export const controlState = () =>
  invoke<ControlState>('control_state').catch(
    () => ({ wifi: null, bluetooth: null, darkMode: false, hotspot: null, batterySaver: false, plugged: false }) as ControlState,
  );
export const setHotspot = (on: boolean) => invoke<void>('control_set_hotspot', { on });
export const setBatterySaver = (on: boolean) => invoke<void>('control_set_battery_saver', { on });
export const setRadio = (kind: 'wifi' | 'bluetooth', on: boolean) => invoke<void>('control_set_radio', { kind, on });
export const setDarkMode = (on: boolean) => invoke<void>('control_set_dark_mode', { on });
export const controlAction = (action: ControlAction) => invoke<void>('control_action', { action });

// ---------------------------------------------------------------- layar island (island/display.rs)

export interface DisplayInfo {
  name: string;
  label: string;
  width: number;
  height: number;
  primary: boolean;
}

export interface DisplaySettings {
  mode: string;
  displays: DisplayInfo[];
}

export const displaySettings = () => invoke<DisplaySettings>('display_settings').catch(() => null);
export const setDisplay = (mode: string) => invoke<DisplaySettings>('display_set', { mode }).catch(() => null);

// ---------------------------------------------------------------- screen time (screentime.rs)

export interface AppUsage {
  exe: string;
  name: string;
  secs: number;
  path: string | null;
}

export interface ScreenTimeReport {
  todaySecs: number;
  apps: AppUsage[];
  week: { date: string; secs: number }[];
}

export const screenTime = () => invoke<ScreenTimeReport>('screentime_report').catch(() => null);

/** 3725 → "1 j 2 m" */
export function duration(secs: number): string {
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  if (h > 0) return `${h} j ${m} m`;
  if (m > 0) return `${m} m`;
  return `${secs} d`;
}

// ---------------------------------------------------------------- task manager (taskmgr.rs)

export interface TaskInfo {
  exe: string;
  name: string;
  count: number;
  memory: number;
  cpu: number;
  protected: boolean;
  path: string | null;
}

export const taskList = () => invoke<TaskInfo[]>('task_list').catch(() => [] as TaskInfo[]);
export const taskEnd = (exe: string) => invoke<number>('task_end', { exe });

/** 1536000 → "1,5 MB" */
export function bytes(n: number): string {
  if (n >= 1024 ** 3) return `${(n / 1024 ** 3).toFixed(1).replace('.', ',')} GB`;
  if (n >= 1024 ** 2) return `${Math.round(n / 1024 ** 2)} MB`;
  return `${Math.round(n / 1024)} KB`;
}

// ---------------------------------------------------------------- sholat & mata

export interface PrayerTime {
  key: string;
  name: string;
  time: string;
  minutes: number;
}

export interface PrayerDay {
  city: string;
  times: PrayerTime[];
  enabled: boolean;
  offsets: Record<string, number>;
}

export const prayerToday = () => invoke<PrayerDay | null>('prayer_today').catch(() => null);
export const setPrayerOffset = (key: string, minutes: number) =>
  invoke<PrayerDay | null>('prayer_set_offset', { key, minutes }).catch(() => null);
export const setPrayerEnabled = (on: boolean) => invoke<void>('prayer_set_enabled', { on }).catch(() => {});

export interface EyeSettings {
  enabled: boolean;
  minutes: number;
}

export const eyeSettings = () => invoke<EyeSettings>('eyecare_get').catch(() => ({ enabled: true, minutes: 20 }));
export const setEyeSettings = (s: EyeSettings) => invoke<EyeSettings>('eyecare_set', { ...s });
