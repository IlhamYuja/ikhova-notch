<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { DOTS_GAP, DOTS_W, BUBBLE, BUBBLE_GAP, PANEL_CHROME, SIZES, WINDOW_BASE_H, WINDOW_PAD, hitRect, panelMaxH, radiusFor, type IslandMode, type Size } from './island/states';
  import { chime } from './island/sound';
  import { islandTransition, SOFT, SOFT_MS } from './island/spring';
  import { accentFromImage, DEFAULT_ACCENT } from './island/accent';
  import Cover from './components/Cover.svelte';
  import MediaPanel from './panels/MediaPanel.svelte';
  import MixerPanel from './panels/MixerPanel.svelte';
  import WeatherPanel from './panels/WeatherPanel.svelte';
  import NotesPanel from './panels/NotesPanel.svelte';
  import RemindersPanel from './panels/RemindersPanel.svelte';
  import TimerPanel from './panels/TimerPanel.svelte';
  import ClipboardPanel from './panels/ClipboardPanel.svelte';
  import ToolsPanel from './panels/ToolsPanel.svelte';
  import ShelfPanel from './panels/ShelfPanel.svelte';
  import SystemPanel from './panels/SystemPanel.svelte';
  import ControlPanel from './panels/ControlPanel.svelte';
  import CalendarPanel from './panels/CalendarPanel.svelte';
  import SearchPanel from './panels/SearchPanel.svelte';
  import MarketPanel from './panels/MarketPanel.svelte';
  import VoicePanel from './panels/VoicePanel.svelte';
  import { meeting } from './modules/meeting.svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import type { PrayerTime } from './modules/wellbeing';

  interface Alert {
    key: string;
    kind: 'reminder' | 'prayer' | 'calendar';
    label: string;
    title: string;
    detail: string;
  }
  import {
    getLyrics,
    lineAt,
    networkState,
    parseLrc,
    privacyState,
    type BluetoothEvent,
    type LyricLine,
    type NetworkState,
    type PrivacyState,
    type Toast,
  } from './modules/status';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { openPath, tools } from './modules/tools.svelte';
  import { player } from './modules/player.svelte';
  import { textVars, theme } from './modules/theme.svelte';
  import { minutesLeft, reminders } from './modules/reminders.svelte';
  import { clockText, timer } from './modules/timer.svelte';
  import WeatherIcon from './components/WeatherIcon.svelte';
  import { describe, getWeather, onWeatherUpdate, round, type WeatherState } from './modules/weather';
  import { EMPTY_MEDIA, initialMedia, mediaControl, mediaSeek, mediaSetRepeat, onMediaUpdate, type MediaAction, type MediaState } from './modules/media';
  import { getVolume, onVolumeUpdate, setVolume, throttle, type VolumeState } from './modules/audio';
  import {
    batteryAlert,
    getBattery,
    listDisplays,
    onBatteryUpdate,
    onBrightnessUpdate,
    setBrightness,
    type BatteryState,
  } from './modules/system';

  type Tab = 'cari' | 'suara' | 'pasar' | 'media' | 'kontrol' | 'mixer' | 'cuaca' | 'catatan' | 'pengingat' | 'kalender' | 'timer' | 'clipboard' | 'shelf' | 'alat' | 'sistem';

  // ---- status ----
  let panel = $state<'compact' | 'expanded'>('compact');
  let tab = $state<Tab>('media');
  type Flash = 'volume' | 'brightness' | 'battery' | 'lowBattery' | 'timerDone' | 'notif' | 'device' | 'privacy';
  let flash = $state<Flash | null>(null);
  let flashTimer: ReturnType<typeof setTimeout> | undefined;
  let reduceMotion = $state(false);
  let clock = $state(formatTime(new Date()));

  /** Media dari aplikasi lain (Spotify, YouTube, dll.) lewat SMTC. */
  let smtc = $state<MediaState>(EMPTY_MEDIA);
  /** Pemutar lokal diutamakan saat memutar, atau saat aplikasi lain tidak sedang memutar. */
  const localActive = $derived(
    player.current !== null && (player.playing || !(smtc.hasSession && smtc.playing && !smtc.own)),
  );
  const media = $derived<MediaState>(
    localActive && player.current
      ? {
          hasSession: true,
          title: player.current.title,
          artist: player.current.artist,
          album: player.current.album,
          app: player.current.live ? 'Radio' : player.current.url ? 'Podcast' : 'Musik lokal',
          playing: player.playing,
          positionMs: player.positionMs,
          durationMs: player.durationMs,
          cover: player.cover,
        }
      : smtc.own
        ? EMPTY_MEDIA
        : smtc,
  );
  let receivedAt = $state(Date.now());
  let now = $state(Date.now());
  let accent = $state(DEFAULT_ACCENT);

  let volume = $state<Omit<VolumeState, 'own'>>({ level: 0, muted: false });
  /** Layar utama untuk notifikasi & Shift+scroll (layar laptop bila ada). */
  let brightness = $state<{ id: string; level: number } | null>(null);
  let battery = $state<BatteryState | null>(null);
  let weather = $state<WeatherState | null>(null);
  const weatherNow = $derived(weather ? describe(weather.code, weather.isDay) : null);
  let bodyHeight = $state(0);
  /** Tinggi panel maksimum (dihitung dari tinggi layar saat panel dibuka). */
  let maxPanelH = $state(panelMaxH());
  /** Aplikasi layar penuh aktif (game, video, presentasi). */
  let fullscreen = $state(false);
  let timerMsg = $state({ label: '', next: '' });
  /** File sedang diseret di atas island. */
  let dragHover = $state(false);
  let privacy = $state<PrivacyState>({ camera: [], microphone: [] });
  let network = $state<NetworkState | null>(null);
  let toast = $state<Toast | null>(null);
  /** Peringatan waktu sholat / acara kalender: tetap tampil sampai ditutup. */
  let eventAlert = $state<Alert | null>(null);
  /** Pesan singkat Bluetooth/Wi-Fi/privasi untuk island. */
  let note = $state({ icon: 'bt' as 'bt' | 'btlow' | 'wifi' | 'nowifi' | 'camera' | 'mic', text: '' });
  let lyricLines = $state<LyricLine[]>([]);
  let lyricsKey = '';

  // ---- turunan ----
  const hasMedia = $derived(media.hasSession && media.title !== '');
  const upcoming = $derived(reminders.upcoming(now));
  const due = $derived(reminders.due);
  /** Peringatan aktif: pengingat jatuh tempo lebih dulu, lalu sholat/kalender. */
  const alert = $derived<Alert | null>(
    due ? { key: `r-${due.id}-${due.at}`, kind: 'reminder', label: 'Pengingat', title: due.title, detail: `Sekarang · ${due.time}` } : eventAlert,
  );
  /** Prioritas: peringatan > panel > notifikasi singkat > musik > timer > hitung mundur > idle.
   *  Peringatan sengaja menutupi panel yang sedang terbuka supaya tidak terlewat. */
  const mode = $derived<IslandMode>(
    alert
      ? 'reminder'
      : panel === 'expanded'
        ? 'expanded'
        : dragHover
          ? 'drop'
          : (flash ??
            (tools.result
              ? 'result'
              : tools.recording
                ? 'recording'
                : meeting.recording
                  ? 'meeting'
                : hasMedia
                  ? 'musik'
                  : timer.active
                    ? 'timer'
                    : upcoming
                      ? 'upcoming'
                      : 'idle')),
  );
  /** Musik + timer bersamaan: timer memisah menjadi gelembung kecil di kanan. */
  const bubble = $derived(mode === 'musik' && timer.active);
  /** Sembunyi saat layar penuh, kecuali ada pengingat atau panel sedang dibuka. */
  const hidden = $derived(fullscreen && panel === 'compact' && !alert);
  const privacyOn = $derived(privacy.camera.length > 0 || privacy.microphone.length > 0);
  const timerShown = $derived(timer.kind === 'stopwatch' ? timer.elapsed(now) : timer.remaining(now));
  const size = $derived<Size>(
    mode === 'expanded' && bodyHeight > 0
      ? { w: SIZES.expanded.w, h: Math.min(maxPanelH, Math.ceil(bodyHeight) + PANEL_CHROME) }
      : SIZES[mode],
  );
  const radius = $derived(radiusFor(size));
  const transition = $derived(islandTransition(reduceMotion));
  const trackLabel = $derived(media.artist ? `${media.title} · ${media.artist}` : media.title);
  const positionMs = $derived(
    localActive
      ? player.positionMs
      : Math.min(media.durationMs || Infinity, media.positionMs + (media.playing ? Math.max(0, now - receivedAt) : 0)),
  );
  const lyric = $derived(lyricLines.length ? lineAt(lyricLines, positionMs) : '');

  // Marquee: hanya berjalan bila judul lebih panjang dari ruangnya.
  let marqueeBox = $state(0);
  let marqueeText = $state(0);
  const marqueeRuns = $derived(marqueeText > marqueeBox + 1 && !reduceMotion);
  const marqueeSeconds = $derived(Math.max(6, (marqueeText + 32) / 28));

  function formatTime(d: Date): string {
    return d.toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit' });
  }

  function applyMedia(next: MediaState) {
    smtc = next;
    receivedAt = Date.now();
    now = receivedAt;
  }

  /** Tampilkan notifikasi singkat, lalu kembali ke state sebelumnya. */
  function showFlash(kind: Flash, ms = 2000) {
    clearTimeout(flashTimer);
    flash = kind;
    flashTimer = setTimeout(() => (flash = null), ms);
  }

  function applyBattery(next: BatteryState) {
    const alert = batteryAlert(battery, next);
    battery = next;
    if (panel === 'expanded') return;
    if (alert === 'plug') showFlash('battery', 2500);
    if (alert === 'low') showFlash('lowBattery', 4000);
  }

  function applyVolume(v: VolumeState) {
    volume = { level: v.level, muted: v.muted };
    // Perubahan dari slider Mixer sendiri tidak memunculkan notifikasi.
    if (!v.own && panel !== 'expanded') showFlash('volume');
  }

  // Kotak kapsul → Rust, agar area di luarnya tembus klik.
  $effect(() => {
    const rect = hidden
      ? { x: 0, y: 0, w: 0, h: 0 }
      : hitRect({
          w: size.w + (bubble ? BUBBLE + BUBBLE_GAP : 0) + (privacyOn ? DOTS_W + DOTS_GAP : 0),
          h: size.h,
        });
    invoke('set_hit_rect', { rect }).catch(() => {});
  });

  // Jendela memanjang ke bawah mengikuti panel. Membesar seketika (sebelum animasi),
  // mengecil setelah animasi penutupan selesai agar kapsul tidak terpotong.
  let windowH = WINDOW_BASE_H;
  $effect(() => {
    const wanted = Math.max(WINDOW_BASE_H, Math.ceil(size.h) + WINDOW_PAD);
    if (wanted === windowH) return;
    if (wanted > windowH) {
      windowH = wanted;
      invoke('set_island_height', { height: wanted }).catch(() => {});
      return;
    }
    const id = setTimeout(() => {
      windowH = wanted;
      invoke('set_island_height', { height: wanted }).catch(() => {});
    }, 750);
    return () => clearTimeout(id);
  });
  $effect(() => {
    if (panel === 'expanded') maxPanelH = panelMaxH();
  });

  // Hemat memori: WebView2 ke level Low 3 detik setelah panel ditutup, Normal saat dibuka.
  $effect(() => {
    if (panel === 'expanded') {
      invoke('set_memory_low', { low: false }).catch(() => {});
      return;
    }
    const id = setTimeout(() => invoke('set_memory_low', { low: true }).catch(() => {}), 3000);
    return () => clearTimeout(id);
  });

  // Warna aksen dari cover album.
  $effect(() => {
    const cover = media.cover;
    if (!cover) {
      accent = DEFAULT_ACCENT;
      return;
    }
    let cancelled = false;
    accentFromImage(cover).then((c) => {
      if (!cancelled) accent = c;
    });
    return () => {
      cancelled = true;
    };
  });

  // Detak jam: cepat saat timer berjalan, lambat untuk hitung mundur pengingat.
  $effect(() => {
    const period = timer.running ? 250 : tools.recording || meeting.recording ? 1000 : 15_000;
    const id = setInterval(() => {
      now = Date.now();
      timer.check(now);
    }, period);
    return () => clearInterval(id);
  });

  // Lirik: diambil saat panel Media terbuka dan lagu berganti.
  $effect(() => {
    if (panel !== 'expanded' || tab !== 'media' || !hasMedia) return;
    const key = `${media.title}\u0001${media.artist}`;
    if (key === lyricsKey) return;
    lyricsKey = key;
    lyricLines = [];
    getLyrics(media.title, media.artist, media.album, media.durationMs).then((lrc) => {
      if (lyricsKey === key) lyricLines = lrc ? parseLrc(lrc) : [];
    });
  });

  function flashNote(icon: typeof note.icon, text: string) {
    note = { icon, text };
    if (panel !== 'expanded') showFlash('device', 2500);
  }

  function applyPrivacy(next: PrivacyState) {
    const newCam = next.camera.filter((a) => !privacy.camera.includes(a));
    const newMic = next.microphone.filter((a) => !privacy.microphone.includes(a));
    privacy = next;
    if (panel === 'expanded') return;
    if (newCam.length) {
      note = { icon: 'camera', text: `Kamera dipakai · ${newCam.join(', ')}` };
      showFlash('privacy', 3000);
    } else if (newMic.length) {
      note = { icon: 'mic', text: `Mikrofon dipakai · ${newMic.join(', ')}` };
      showFlash('privacy', 3000);
    }
  }

  // Hasil alat (screenshot/rekaman/warna) tampil 4,5 detik lalu hilang.
  $effect(() => {
    if (!tools.result) return;
    const id = setTimeout(() => (tools.result = null), 4500);
    return () => clearTimeout(id);
  });

  /** Jalankan alat setelah panel tertutup, agar tidak menghalangi. */
  function runCapture(action: () => void) {
    if (panel === 'expanded') {
      collapse();
      setTimeout(action, 350);
    } else {
      action();
    }
  }

  function onHotkey(action: string) {
    if (action === 'toggle') return panel === 'expanded' ? collapse() : expand();
    if (action === 'screenshot') return runCapture(() => tools.screenshot());
    if (action === 'screenshot-area') return runCapture(() => tools.screenshotArea());
    if (action === 'record') return runCapture(() => tools.toggleRecording());
    if (action === 'picker') return runCapture(() => tools.openPicker());
    if (action === 'search') {
      // Fokus keyboard ke island agar bisa langsung mengetik.
      getCurrentWindow().setFocus().catch(() => {});
      if (panel === 'expanded' && tab === 'cari') return collapse();
      tab = 'cari';
      expand();
    }
  }

  // Peringatan berbunyi berulang (tiap 15 dtk, maks. 5 menit) sampai ditanggapi.
  const alertKey = $derived(alert?.key ?? '');
  $effect(() => {
    if (!alertKey) return;
    let rings = 0;
    chime('reminder');
    const id = setInterval(() => {
      if (++rings >= 20) return clearInterval(id);
      chime('reminder');
    }, 15_000);
    return () => clearInterval(id);
  });

  function dismissAlert(a: Alert) {
    if (a.kind === 'reminder' && due) reminders.complete(due.id);
    else eventAlert = null;
  }

  // Jam progres hanya berdetak saat panel Media terbuka dan lagu diputar.
  $effect(() => {
    if (mode !== 'expanded' || tab !== 'media' || !media.playing) return;
    const id = setInterval(() => (now = Date.now()), 500);
    return () => clearInterval(id);
  });

  function expand() {
    if (panel === 'compact') {
      clearTimeout(flashTimer);
      flash = null;
      panel = 'expanded';
    }
  }

  function collapse() {
    panel = 'compact';
    bodyHeight = 0;
  }

  /** Ulang satu lagu untuk aplikasi yang tidak punya mode ulang sendiri (mis. YouTube di Chrome):
   *  saat lagu hampir habis, posisi dikembalikan ke awal. */
  let extLoop = $state(false);
  let extLoopTitle = '';
  $effect(() => {
    // Lagu berganti (dipilih pengguna) → matikan pengulangan.
    if (media.title !== extLoopTitle) {
      extLoopTitle = media.title;
      extLoop = false;
    }
  });
  $effect(() => {
    if (!extLoop || localActive || !media.playing || media.durationMs <= 0) return;
    const id = setInterval(() => {
      const pos = smtc.positionMs + (Date.now() - receivedAt);
      if (pos >= smtc.durationMs - 1500) seekExternal(0);
    }, 500);
    return () => clearInterval(id);
  });

  function seekExternal(ms: number) {
    const clamped = Math.max(0, Math.min(ms, smtc.durationMs || ms));
    mediaSeek(clamped);
    smtc = { ...smtc, positionMs: clamped };
    receivedAt = Date.now();
    now = receivedAt;
  }

  function cycleExternalRepeat() {
    if (smtc.canRepeat) {
      const next = smtc.repeat === 'off' ? 'all' : smtc.repeat === 'all' ? 'one' : 'off';
      smtc = { ...smtc, repeat: next };
      mediaSetRepeat(next);
    } else {
      extLoop = !extLoop;
    }
  }

  function control(action: MediaAction) {
    if (localActive) {
      if (action === 'toggle') player.toggle();
      else if (action === 'next') player.next();
      else player.previous();
      return;
    }
    if (action === 'toggle') {
      // Respons instan; status asli menyusul lewat event SMTC.
      smtc = { ...smtc, playing: !smtc.playing, positionMs };
      receivedAt = Date.now();
    }
    mediaControl(action);
  }

  // Scroll di atas island (saat tidak terbuka): volume, atau kecerahan dengan Shift. 2% per langkah.
  const sendVolume = throttle((v: number) => setVolume(v), 40);
  const sendBrightness = throttle((id: string, v: number) => setBrightness(id, v), 120);
  let wheelRest = 0;
  function onWheel(e: WheelEvent) {
    if (panel === 'expanded') return;
    // Shift+scroll di sebagian mouse dilaporkan sebagai scroll horizontal.
    wheelRest += e.deltaY || e.deltaX;
    const steps = Math.trunc(wheelRest / 50);
    if (steps === 0) return;
    wheelRest -= steps * 50;
    if (e.shiftKey && brightness) {
      const level = Math.max(0, Math.min(100, brightness.level - steps * 2));
      brightness = { ...brightness, level };
      sendBrightness(brightness.id, level);
      showFlash('brightness');
      return;
    }
    const level = Math.max(0, Math.min(100, volume.level - steps * 2));
    volume = { ...volume, level };
    sendVolume(level);
    showFlash('volume');
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && panel === 'expanded') collapse();
  }

  onMount(() => {
    player.init();
    meeting.init();
    theme.init();
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    const syncMotion = () => (reduceMotion = mq.matches);
    syncMotion();
    mq.addEventListener('change', syncMotion);

    const tick = setInterval(() => (clock = formatTime(new Date())), 15_000);
    // Klik di luar island (fokus pindah ke aplikasi lain) menutup panel, seperti di ponsel.
    const onBlur = () => {
      // Popup bawaan (dropdown, pemilih jam/tanggal) juga memicu blur: jangan tutup panel.
      const active = document.activeElement;
      if (active?.matches('select, input[type="time"], input[type="date"]')) return;
      if (panel === 'expanded') collapse();
    };
    window.addEventListener('blur', onBlur);

    const unlisteners: Array<() => void> = [];
    onMediaUpdate(applyMedia).then((fn) => unlisteners.push(fn));
    onVolumeUpdate(applyVolume).then((fn) => unlisteners.push(fn));
    onBrightnessUpdate((b) => {
      if (brightness && b.id !== brightness.id) return;
      brightness = { id: b.id, level: b.level };
      if (!b.own && panel !== 'expanded') showFlash('brightness');
    }).then((fn) => unlisteners.push(fn));
    onBatteryUpdate(applyBattery).then((fn) => unlisteners.push(fn));
    onWeatherUpdate((w) => (weather = w)).then((fn) => unlisteners.push(fn));
    getWeather().then((w) => w && (weather = w));
    listDisplays().then((d) => d[0] && (brightness = { id: d[0].id, level: d[0].level }));
    getBattery().then((b) => b && (battery = b));
    initialMedia().then(applyMedia);
    getVolume().then((v) => v && (volume = { level: v.level, muted: v.muted }));
    reminders.init();
    tools.init();
    privacyState().then((p) => (privacy = p));
    networkState().then((n) => (network = n));
    listen<PrivacyState>('privacy-update', (e) => applyPrivacy(e.payload))
      .then((fn) => unlisteners.push(fn))
      .catch(() => {});
    listen<NetworkState>('network-update', (e) => {
      const was = network;
      network = e.payload;
      if (was && was.connected && !e.payload.connected) flashNote('nowifi', 'Koneksi internet terputus');
      else if (e.payload.connected && (!was?.connected || was.ssid !== e.payload.ssid)) {
        flashNote('wifi', e.payload.ssid ? `Terhubung ke ${e.payload.ssid}` : 'Terhubung ke internet');
      }
    })
      .then((fn) => unlisteners.push(fn))
      .catch(() => {});
    listen<BluetoothEvent>('bluetooth-update', (e) => {
      const { name, connected, battery } = e.payload;
      flashNote('bt', `${name} ${connected ? 'tersambung' : 'terputus'}${connected && battery !== null ? ` · ${battery}%` : ''}`);
    })
      .then((fn) => unlisteners.push(fn))
      .catch(() => {});
    listen<BluetoothEvent>('bluetooth-battery-low', (e) =>
      flashNote('btlow', `Baterai ${e.payload.name} lemah · ${e.payload.battery ?? 0}%`),
    )
      .then((fn) => unlisteners.push(fn))
      .catch(() => {});
    listen<PrayerTime>('prayer-due', (e) => {
      const p = e.payload;
      eventAlert = { key: `p-${p.key}-${Date.now()}`, kind: 'prayer', label: 'Waktu sholat', title: `Waktunya ${p.name}`, detail: `${p.time} · Mari bersiap sholat` };
    })
      .then((fn) => unlisteners.push(fn))
      .catch(() => {});
    listen<{ title: string; start: number; calendar: string }>('calendar-event', (e) => {
      const d = new Date(e.payload.start);
      const hm = `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
      eventAlert = { key: `c-${e.payload.start}-${e.payload.title}`, kind: 'calendar', label: e.payload.calendar || 'Kalender', title: e.payload.title, detail: `Dimulai ${hm}` };
    })
      .then((fn) => unlisteners.push(fn))
      .catch(() => {});
    listen<number>('eye-break', (e) => {
      if (fullscreen) return; // jangan ganggu film/game layar penuh
      toast = { id: Date.now(), app: 'Istirahat mata', title: 'Lihat sesuatu yang jauh', body: `Sudah ${e.payload} menit di depan layar · istirahatkan mata 20 detik` };
      if (panel !== 'expanded') showFlash('notif', 20_000);
    })
      .then((fn) => unlisteners.push(fn))
      .catch(() => {});
    listen<Toast>('notification', (e) => {
      toast = e.payload;
      if (panel !== 'expanded' && !fullscreen) showFlash('notif', 5000);
    })
      .then((fn) => unlisteners.push(fn))
      .catch(() => {});
    listen<string>('hotkey', (e) => onHotkey(e.payload))
      .then((fn) => unlisteners.push(fn))
      .catch(() => {});
    // Seret file dari Explorer ke island → simpan di shelf.
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === 'enter' || p.type === 'over') dragHover = true;
        else if (p.type === 'leave') dragHover = false;
        else if (p.type === 'drop') {
          dragHover = false;
          if (p.paths.length) {
            tools.addToShelf(p.paths);
            tab = 'shelf';
            expand();
          }
        }
      })
      .then((fn) => unlisteners.push(fn))
      .catch(() => {});
    timer.onFinish = (label, next) => {
      timerMsg = { label, next };
      if (panel !== 'expanded') showFlash('timerDone', 5000);
      chime('timer');
    };
    listen<boolean>('fullscreen-update', (e) => (fullscreen = e.payload))
      .then((fn) => unlisteners.push(fn))
      .catch(() => {});
    invoke<boolean>('fullscreen_state').then((v) => (fullscreen = v)).catch(() => {});

    return () => {
      mq.removeEventListener('change', syncMotion);
      window.removeEventListener('blur', onBlur);
      clearInterval(tick);
      clearTimeout(flashTimer);
      unlisteners.forEach((fn) => fn());
    };
  });
</script>

<svelte:window onkeydown={onKeydown} />

{#snippet tabButton(id: Tab, label: string, icon: import('svelte').Snippet)}
  <button class={['tab', tab === id && 'on']} aria-label={label} aria-pressed={tab === id} onclick={() => (tab = id)}>
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{@render icon()}</svg>
    <span class="tip" aria-hidden="true">{label}</span>
  </button>
{/snippet}

{#snippet batteryGlyph(percent: number, color: string)}
  <span class="glyph" role="img" aria-label="Baterai {percent} persen">
    <span class="glyph-body"><span style:width="{Math.max(6, percent)}%" style:background={color}></span></span>
    <span class="glyph-cap"></span>
  </span>
{/snippet}

{#snippet resultView(r: import('./modules/tools.svelte').Result)}
  <div class="row result">
    {#if r.kind === 'color'}
      <span class="result-thumb" style:background={r.color}></span>
    {:else if r.preview}
      <img class="result-thumb" src={r.preview} alt="" />
    {:else}
      <span class="result-thumb video">
        <svg width="20" height="20" viewBox="0 0 24 24" fill="#ff6961" aria-hidden="true"><circle cx="12" cy="12" r="6" /></svg>
      </span>
    {/if}
    <span class="low-text grow">
      <span class="strong ellipsis">{r.title}</span>
      <span class="muted ellipsis">{r.detail}</span>
    </span>
    {#if r.path}
      <button class="pill-btn primary" onclick={(e) => (e.stopPropagation(), openPath(r.path!), (tools.result = null))}>Buka</button>
    {/if}
  </div>
{/snippet}

{#snippet ring(p: number)}
  <svg width="22" height="22" viewBox="0 0 22 22" aria-hidden="true" style="flex:none">
    <circle cx="11" cy="11" r="8" fill="none" stroke="rgba(255,255,255,.2)" stroke-width="3" />
    <circle cx="11" cy="11" r="8" fill="none" stroke="#60cdff" stroke-width="3" stroke-linecap="round" stroke-dasharray="50.27" stroke-dashoffset={50.27 * (1 - p)} transform="rotate(-90 11 11)" />
  </svg>
{/snippet}

{#snippet iconMedia()}<path d="M9 18V5l12-2v13" /><circle cx="6" cy="18" r="3" /><circle cx="18" cy="16" r="3" />{/snippet}
{#snippet iconCuaca()}<path d="M7 18h10a4 4 0 0 0 0-8 6 6 0 0 0-11.5 1.5A3.3 3.3 0 0 0 7 18z" />{/snippet}
{#snippet iconCatatan()}<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" /><path d="M14 3v6h6M8 13h8M8 17h5" />{/snippet}
{#snippet iconPengingat()}<path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9" /><path d="M10.3 21a1.9 1.9 0 0 0 3.4 0" />{/snippet}
{#snippet iconTimer()}<circle cx="12" cy="13" r="8" /><path d="M12 9v4l2 2M9 2h6" />{/snippet}
{#snippet iconClipboard()}<rect x="8" y="2" width="8" height="4" rx="1" /><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2" />{/snippet}
{#snippet iconShelf()}<path d="M22 12h-6l-2 3h-4l-2-3H2" /><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z" />{/snippet}
{#snippet iconAlat()}<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.8-3.8a6 6 0 0 1-7.9 7.9l-6.9 6.9a2.1 2.1 0 0 1-3-3l6.9-6.9a6 6 0 0 1 7.9-7.9z" />{/snippet}
{#snippet iconSuara()}<rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3M8 21h8" />{/snippet}
{#snippet iconPasar()}<path d="M3 17l6-6 4 4 8-8" /><path d="M14 7h7v7" />{/snippet}
{#snippet iconCari()}<circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" />{/snippet}
{#snippet iconKontrol()}<rect x="2" y="5" width="20" height="6" rx="3" /><circle cx="16" cy="8" r="1.6" /><rect x="2" y="13" width="20" height="6" rx="3" /><circle cx="8" cy="16" r="1.6" />{/snippet}
{#snippet iconKalender()}<rect x="3" y="5" width="18" height="16" rx="3" /><path d="M3 10h18M8 3v4M16 3v4" />{/snippet}
{#snippet iconSistem()}<path d="M12 14l4-4" /><path d="M3.3 19a9 9 0 1 1 17.4 0z" />{/snippet}
{#snippet iconMixer()}<path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6" />{/snippet}

<main class={['stage', hidden && 'hidden']} style:--accent={accent} style:--island-bg={theme.current.bg}
  style:--tint={theme.current.tint}
  style:--fg={textVars(theme.current).fg}
  style:--fg-1={textVars(theme.current).fg1}
  style:--fg-2={textVars(theme.current).fg2}
  style:--fg-3={textVars(theme.current).fg3}
  style:--fg-rgb={textVars(theme.current).rgb}
  style:--on-tint={textVars(theme.current).onTint}
  style:color-scheme={theme.current.light ? 'light' : 'dark'}
  aria-hidden={hidden}>
  <!-- role dinamis: tombol saat tertutup (tabindex 0), dialog saat terbuka (tabindex -1) -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="notch">
  <span class="ear left" aria-hidden="true"></span>
  <span class="ear right" aria-hidden="true"></span>
  <div
    class={['island', panel === 'expanded' && 'open']}
    role={panel === 'expanded' ? 'dialog' : 'button'}
    tabindex={panel === 'expanded' ? -1 : 0}
    aria-label={panel === 'expanded'
      ? 'Panel Ikhova Notch'
      : hasMedia
        ? `Sedang diputar: ${trackLabel}. Klik untuk membuka.`
        : 'Ikhova Notch. Klik untuk membuka.'}
    style:width="{size.w}px"
    style:height="{size.h}px"
    style:border-radius="0 0 {radius}px {radius}px"
    style:transition
    onclick={expand}
    oncontextmenu={(e) => e.preventDefault()}
    onwheel={onWheel}
    onkeydown={(e) => panel === 'compact' && (e.key === 'Enter' || e.key === ' ') && expand()}
  >
    {#key mode}
      <div class={['content', reduceMotion && 'still']}>
        {#if mode === 'idle'}
          <div class="row idle">
            <span class="strong">{clock}</span>
            {#if weather && weatherNow}
              <span class="idle-weather" title="{weatherNow.text}, {weather.place.name}">
                <WeatherIcon kind={weatherNow.icon} size={16} />{round(weather.temperature)}°
              </span>
            {:else}
              <span class="muted">Ikhova Notch</span>
            {/if}
          </div>
        {:else if mode === 'musik'}
          <div class="row music">
            <Cover src={media.cover} size={24} radius={7} {accent} />
            <span class={['marquee', marqueeRuns && 'masked']} bind:clientWidth={marqueeBox}>
              <span class={['track', marqueeRuns && 'run']} style:animation-duration="{marqueeSeconds}s">
                <span class="t" bind:clientWidth={marqueeText}>{trackLabel}</span>
                {#if marqueeRuns}<span class="t" aria-hidden="true">{trackLabel}</span>{/if}
              </span>
            </span>
            <span class={['bars', !media.playing && 'paused']} aria-hidden="true">
              <span style="height:10px"></span><span style="height:16px;animation-delay:.15s"></span><span style="height:12px;animation-delay:.3s"></span><span style="height:15px;animation-delay:.45s"></span>
            </span>
          </div>
        {:else if mode === 'volume'}
          <div class="row volume">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" role="img" aria-label={volume.muted ? 'Suara dibisukan' : 'Volume'}>
              <path d="M11 5 6 9H3v6h3l5 4z" />
              {#if volume.muted}<path d="m22 9-6 6M16 9l6 6" />{:else}<path d="M15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13" />{/if}
            </svg>
            <span class="track-bar"><span class={['fill', volume.muted && 'muted-fill']} style:width="{volume.level}%" style:transition={reduceMotion ? 'none' : `width ${SOFT_MS}ms ${SOFT}`}></span></span>
            <span class="strong num">{volume.level}</span>
          </div>
        {:else if mode === 'brightness' && brightness}
          <div class="row volume">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="#ffd166" stroke-width="2" stroke-linecap="round" role="img" aria-label="Kecerahan"><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></svg>
            <span class="track-bar"><span class="fill sun" style:width="{brightness.level}%" style:transition={reduceMotion ? 'none' : `width ${SOFT_MS}ms ${SOFT}`}></span></span>
            <span class="strong num">{brightness.level}</span>
          </div>
        {:else if mode === 'battery' && battery}
          <div class="row battery">
            {#if battery.plugged}
              <svg width="16" height="16" viewBox="0 0 24 24" fill="#30d158" aria-hidden="true"><path d="M13 2 4 14h7l-1 8 9-12h-7z" /></svg>
              <span class="strong grow">{battery.charging ? 'Mengisi daya' : 'Charger terpasang'}</span>
            {:else}
              <span class="strong grow">Charger dicabut</span>
            {/if}
            <span class={['strong', 'pct', battery.plugged && 'green']}>{battery.percent}%</span>
            {@render batteryGlyph(battery.percent, battery.plugged ? '#30d158' : battery.percent <= 20 ? '#ff453a' : '#ffffff')}
          </div>
        {:else if mode === 'lowBattery' && battery}
          <div class="row low">
            {@render batteryGlyph(battery.percent, '#ff453a')}
            <span class="low-text">
              <span class="strong red">Baterai lemah · {battery.percent}%</span>
              <span class="muted">Colokkan charger</span>
            </span>
          </div>
        {:else if mode === 'reminder' && alert}
          <div class="alert" role="alertdialog" aria-label={alert.label}>
            <div class="alert-head">
              <span class="alert-icon" aria-hidden="true">
                {#if alert.kind === 'prayer'}
                  <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5Z" /><path d="m17 4 .6 1.4L19 6l-1.4.6L17 8l-.6-1.4L15 6l1.4-.6Z" /></svg>
                {:else if alert.kind === 'calendar'}
                  <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="5" width="17" height="15.5" rx="3" /><path d="M3.5 10h17M8 3v4M16 3v4" /></svg>
                {:else}
                  <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9" /><path d="M10.3 21a1.9 1.9 0 0 0 3.4 0" /></svg>
                {/if}
              </span>
              <span class="alert-text">
                <span class="alert-label">{alert.label}</span>
                <span class="alert-title">{alert.title}</span>
                <span class="alert-detail">{alert.detail}</span>
              </span>
            </div>
            <div class="alert-actions">
              {#if alert.kind === 'reminder' && due}
                <button class="pill-btn" onclick={(e) => (e.stopPropagation(), reminders.snooze(due.id, 5))}>Tunda 5 menit</button>
                <button class="pill-btn primary" onclick={(e) => (e.stopPropagation(), dismissAlert(alert!))}>Selesai</button>
              {:else}
                <button class="pill-btn primary" onclick={(e) => (e.stopPropagation(), dismissAlert(alert!))}>Oke</button>
              {/if}
            </div>
          </div>
        {:else if mode === 'upcoming' && upcoming}
          <div class="row compact-info">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="var(--accent)" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9" /><path d="M10.3 21a1.9 1.9 0 0 0 3.4 0" /></svg>
            <span class="strong ellipsis grow">{upcoming.title}</span>
            <span class="muted num-wide">{minutesLeft(upcoming.at - now)}</span>
          </div>
        {:else if mode === 'timer'}
          <div class="row compact-info">
            {@render ring(timer.progress(now))}
            <span class="muted grow">{timer.kind === 'pomodoro' ? timer.phase[0].toUpperCase() + timer.phase.slice(1) : timer.kind === 'stopwatch' ? 'Stopwatch' : 'Timer'}</span>
            <span class={['strong', 'num-wide', !timer.running && 'dim']}>{clockText(timerShown)}</span>
          </div>
        {:else if mode === 'drop'}
          <div class="drop-zone">
            <div class="drop-inner">
              <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="#60cdff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M22 12h-6l-2 3h-4l-2-3H2" /><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z" /></svg>
              <span class="low-text">
                <span class="strong">Lepaskan untuk simpan ke shelf</span>
                <span class="muted">File disimpan sementara, tidak disalin</span>
              </span>
            </div>
          </div>
        {:else if mode === 'recording' && tools.recording}
          <div class="row rec">
            <span class="rec-dot"></span>
            <span class="rec-label">REC</span>
            <span class="strong num-wide grow">{clockText(now - tools.recording.startedAt)}</span>
            <button class="stop" aria-label="Hentikan rekaman" onclick={(e) => (e.stopPropagation(), tools.toggleRecording())}><span></span></button>
          </div>
        {:else if mode === 'meeting'}
          <div class="row rec">
            <span class="rec-dot"></span>
            <span class="rec-label">Mencatat</span>
            <span class="strong num-wide grow">{clockText(now - meeting.startedAt)}</span>
            <button class="stop" aria-label="Selesai mencatat meeting" onclick={(e) => (e.stopPropagation(), meeting.stop())}><span></span></button>
          </div>
        {:else if mode === 'result' && tools.result}
          {@render resultView(tools.result)}
        {:else if mode === 'notif' && toast}
          <div class="row notif">
            <span class="notif-icon" aria-hidden="true">{(toast.app || '?').slice(0, 1).toUpperCase()}</span>
            <span class="low-text grow">
              <span class="ellipsis"><span class="strong">{toast.title}</span>{#if toast.app}<span class="muted"> · {toast.app}</span>{/if}</span>
              <span class="muted ellipsis">{toast.body}</span>
            </span>
          </div>
        {:else if mode === 'device' || mode === 'privacy'}
          <div class="row compact-info">
            {#if note.icon === 'bt' || note.icon === 'btlow'}
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke={note.icon === 'btlow' ? '#ff6961' : '#60cdff'} stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m7 7 10 10-5 5V2l5 5L7 17" /></svg>
            {:else if note.icon === 'wifi' || note.icon === 'nowifi'}
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke={note.icon === 'wifi' ? '#60cdff' : '#ff6961'} stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M2 8.8a15 15 0 0 1 20 0M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 19.5h.01" /></svg>
            {:else}
              <span class="pdot" style:background={note.icon === 'camera' ? '#30d158' : '#ff9f0a'}></span>
            {/if}
            <span class="strong ellipsis grow">{note.text}</span>
          </div>
        {:else if mode === 'timerDone'}
          <div class="row low">
            {@render ring(1)}
            <span class="low-text">
              <span class="strong">{timerMsg.label}</span>
              <span class="muted">{timerMsg.next}</span>
            </span>
          </div>
        {:else}
          <div class="panel">
            <div class="tabs">
              {@render tabButton('cari', 'Cari', iconCari)}
              {@render tabButton('media', 'Media', iconMedia)}
              {@render tabButton('kontrol', 'Kontrol', iconKontrol)}
              {@render tabButton('mixer', 'Mixer', iconMixer)}
              {@render tabButton('cuaca', 'Cuaca', iconCuaca)}
              {@render tabButton('catatan', 'Catatan', iconCatatan)}
              {@render tabButton('pengingat', 'Pengingat', iconPengingat)}
              {@render tabButton('kalender', 'Kalender', iconKalender)}
              {@render tabButton('timer', 'Timer', iconTimer)}
              {@render tabButton('clipboard', 'Clipboard', iconClipboard)}
              {@render tabButton('shelf', 'File shelf', iconShelf)}
              {@render tabButton('alat', 'Alat', iconAlat)}
              {@render tabButton('pasar', 'Pasar', iconPasar)}
              {@render tabButton('suara', 'Meeting & terjemah', iconSuara)}
              {@render tabButton('sistem', 'Sistem', iconSistem)}
            </div>
            <div class="body" style:max-height="{maxPanelH - PANEL_CHROME}px">
              <div bind:clientHeight={bodyHeight}>
              {#key tab}
                <div class={['content', reduceMotion && 'still']}>
                  {#if tab === 'media'}
                    <MediaPanel
                      {media}
                      {positionMs}
                      {accent}
                      {lyric}
                      {lyricLines}
                      local={localActive}
                      repeat={smtc.canRepeat ? (smtc.repeat ?? 'off') : extLoop ? 'one' : 'off'}
                      oncontrol={control}
                      onseek={seekExternal}
                      onrepeat={cycleExternalRepeat}
                    />
                  {:else if tab === 'mixer'}
                    <MixerPanel master={volume} />
                  {:else if tab === 'cuaca'}
                    <WeatherPanel {weather} />
                  {:else if tab === 'catatan'}
                    <NotesPanel />
                  {:else if tab === 'pengingat'}
                    <RemindersPanel />
                  {:else if tab === 'timer'}
                    <TimerPanel {now} />
                  {:else if tab === 'clipboard'}
                    <ClipboardPanel />
                  {:else if tab === 'shelf'}
                    <ShelfPanel />
                  {:else if tab === 'alat'}
                    <ToolsPanel {now} oncapture={runCapture} />
                  {:else if tab === 'suara'}
                    <VoicePanel {now} onopennotes={() => (tab = 'catatan')} />
                  {:else if tab === 'pasar'}
                    <MarketPanel />
                  {:else if tab === 'cari'}
                    <SearchPanel ondone={collapse} />
                  {:else if tab === 'kontrol'}
                    <ControlPanel master={volume} onmixer={() => (tab = 'mixer')} />
                  {:else if tab === 'kalender'}
                    <CalendarPanel />
                  {:else}
                    <SystemPanel {privacy} {network} />
                  {/if}
                </div>
              {/key}
              </div>
            </div>
          </div>
        {/if}
      </div>
    {/key}
  </div>
  </div>
  {#if privacyOn}
    <div class="dots" title={[privacy.camera.length ? `Kamera: ${privacy.camera.join(', ')}` : '', privacy.microphone.length ? `Mikrofon: ${privacy.microphone.join(', ')}` : ''].filter(Boolean).join(' · ')} role="img" aria-label="Kamera atau mikrofon sedang dipakai">
      {#if privacy.camera.length}<span class="pdot" style:background="#30d158"></span>{/if}
      {#if privacy.microphone.length}<span class="pdot" style:background="#ff9f0a"></span>{/if}
    </div>
  {/if}
  <div
    class={['bubble', bubble && 'show']}
    style:width="{bubble ? BUBBLE : 0}px"
    style:margin-left="{bubble ? BUBBLE_GAP : 0}px"
    style:transition={reduceMotion ? 'none' : transition}
    aria-hidden={!bubble}
  >
    {#if bubble}
      <span class="bubble-ring" title="{clockText(timerShown)} tersisa">{@render ring(timer.progress(now))}</span>
    {/if}
  </div>
</main>

<style>
  /* Island menempel ke tepi atas layar seperti notch: sisi atas rata, sudut bawah
     membulat, dan dua "bahu" cekung di sudut atas yang menyambung ke tepi layar. */
  .stage {
    --island-bg: rgba(10, 11, 14, 0.97);
    --ear: 10px;
    /* Warna teks dasar ikut tema (body tidak tahu variabel tema yang dipasang di sini). */
    color: var(--fg, #fff);
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 0;
  }
  .notch {
    position: relative;
    flex: none;
  }
  .ear {
    position: absolute;
    top: 0;
    width: var(--ear);
    height: var(--ear);
    pointer-events: none;
  }
  .ear.left {
    left: calc(-1 * var(--ear));
    background: radial-gradient(circle at 0 100%, transparent calc(var(--ear) - 0.5px), var(--island-bg) var(--ear));
  }
  .ear.right {
    right: calc(-1 * var(--ear));
    background: radial-gradient(circle at 100% 100%, transparent calc(var(--ear) - 0.5px), var(--island-bg) var(--ear));
  }

  .stage {
    transition:
      opacity 0.3s ease,
      transform 0.3s ease;
  }
  .stage.hidden {
    opacity: 0;
    transform: translateY(-12px) scale(0.92);
    pointer-events: none;
  }
  .stage.hidden :global(*) {
    animation-play-state: paused !important;
  }

  .bubble {
    flex: none;
    height: 36px;
    border-radius: 0 0 18px 18px;
    overflow: hidden;
    box-sizing: border-box;
    background: var(--island-bg);
    display: flex;
    align-items: center;
    justify-content: center;
    opacity: 0;
  }
  .bubble.show {
    opacity: 1;
    box-shadow: 0 12px 28px rgba(0, 0, 0, 0.38);
  }
  .dots {
    order: 3;
    flex: none;
    width: 30px;
    height: 22px;
    margin-left: 6px;
    border-radius: 0 0 11px 11px;
    background: var(--island-bg);
    box-sizing: border-box;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
  }
  .pdot {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 4px;
  }
  .notif {
    gap: 12px;
    padding: 0 18px 0 14px;
    font-size: 13px;
  }
  .notif-icon {
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.14);
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
  }
  .bubble-ring {
    display: flex;
  }

  .island {
    position: relative;
    overflow: hidden;
    box-sizing: border-box;
    background: var(--island-bg);
    box-shadow:
      0 12px 28px rgba(0, 0, 0, 0.38),
      inset 0 -1px 0 rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    transform-origin: top center;
    cursor: pointer;
    outline: none;
  }
  .island.open {
    cursor: default;
  }
  .island:not(.open):hover {
    transform: scale(1.02);
  }
  .island:not(.open):active {
    transform: scale(0.97);
  }
  .island:focus-visible {
    box-shadow: inset 0 0 0 2px var(--tint, #60cdff);
  }

  .content {
    width: 100%;
    height: 100%;
    animation: enter 0.5s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .body {
    overflow-x: hidden;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
    scrollbar-color: rgba(var(--fg-rgb, 255, 255, 255), 0.25) transparent;
  }
  .content.still {
    animation: none;
  }
  @keyframes enter {
    0%,
    35% {
      opacity: 0;
      filter: blur(6px);
      transform: scale(0.9);
    }
    100% {
      opacity: 1;
      filter: blur(0);
      transform: none;
    }
  }

  .row {
    height: 100%;
    display: flex;
    align-items: center;
    box-sizing: border-box;
  }
  .idle {
    justify-content: space-between;
    padding: 0 16px;
    font-size: 13px;
  }
  .music {
    gap: 10px;
    padding: 0 14px 0 6px;
  }
  .volume {
    gap: 14px;
    padding: 0 22px;
  }

  .strong {
    font-weight: 600;
  }
  .ellipsis {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .compact-info {
    gap: 10px;
    padding: 0 16px 0 10px;
    font-size: 13px;
  }
  .num-wide {
    font-variant-numeric: tabular-nums;
  }
  .dim {
    opacity: 0.6;
  }
  .alert {
    height: 100%;
    box-sizing: border-box;
    padding: 16px 18px 14px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }
  .alert-head {
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
  }
  .alert-icon {
    flex: none;
    width: 48px;
    height: 48px;
    border-radius: 24px;
    display: grid;
    place-items: center;
    color: var(--on-tint, #04121c);
    background: var(--tint, #60cdff);
    animation: alert-ring 1.6s ease-out infinite;
  }
  @keyframes alert-ring {
    0% {
      box-shadow: 0 0 0 0 color-mix(in srgb, var(--tint, #60cdff) 55%, transparent);
    }
    100% {
      box-shadow: 0 0 0 12px transparent;
    }
  }
  .alert-text {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
  .alert-label {
    font-size: 11px;
    color: var(--fg-3, #8b919a);
  }
  .alert-title {
    font-size: 17px;
    font-weight: 650;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .alert-detail {
    font-size: 12px;
    color: var(--fg-2, #c9ced6);
  }
  .alert-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .alert-actions .pill-btn {
    height: 34px;
    padding: 0 18px;
  }
  @media (prefers-reduced-motion: reduce) {
    .alert-icon {
      animation: none;
    }
  }
  .pill-btn {
    flex: none;
    height: 36px;
    padding: 0 12px;
    border-radius: 18px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.16);
    font-size: 12px;
    font-weight: 600;
  }
  .pill-btn.primary {
    background: var(--tint, #60cdff);
    color: #000;
  }
  .drop-zone {
    height: 100%;
    padding: 8px;
    box-sizing: border-box;
  }
  .drop-inner {
    height: 100%;
    box-sizing: border-box;
    border-radius: 24px;
    border: 1.5px dashed var(--tint, #60cdff);
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 14px;
    font-size: 13px;
  }
  .rec {
    gap: 10px;
    padding: 0 5px 0 16px;
    font-size: 13px;
  }
  .rec-dot {
    width: 10px;
    height: 10px;
    border-radius: 5px;
    background: #ff453a;
    animation: blink 1.2s ease-in-out infinite;
  }
  @keyframes blink {
    50% {
      opacity: 0.35;
    }
  }
  .rec-label {
    font-size: 12px;
    font-weight: 600;
    color: #ff7a72;
  }
  .stop {
    width: 28px;
    height: 28px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.18);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .stop > span {
    width: 10px;
    height: 10px;
    border-radius: 2px;
    background: #fff;
  }
  .result {
    gap: 12px;
    padding: 0 14px 0 12px;
    font-size: 13px;
  }
  .result-thumb {
    flex: none;
    width: 80px;
    height: 48px;
    border-radius: 10px;
    object-fit: cover;
    box-shadow: inset 0 0 0 1px rgba(var(--fg-rgb, 255, 255, 255), 0.18);
  }
  .result-thumb.video {
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
  }
  .idle-weather {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--fg-1, #d6d9de);
    font-weight: 600;
  }
  .muted {
    color: var(--fg-2, #b8bcc4);
  }
  .num {
    width: 26px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  /* ---- judul berjalan ---- */
  .marquee {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    font-size: 12px;
    font-weight: 500;
    color: var(--fg-1, #e8eaed);
  }
  .marquee.masked {
    mask-image: linear-gradient(90deg, transparent, #000 10px, #000 calc(100% - 14px), transparent);
  }
  .track {
    display: inline-flex;
  }
  .track .t {
    display: inline-block;
  }
  .track.run {
    animation: marquee linear infinite;
  }
  .track.run .t {
    padding-right: 32px;
  }
  @keyframes marquee {
    0%,
    12% {
      transform: translateX(0);
    }
    100% {
      transform: translateX(-50%);
    }
  }

  /* ---- gelombang ---- */
  .bars {
    display: flex;
    align-items: center;
    gap: 3px;
    height: 16px;
  }
  .bars > span {
    width: 3px;
    border-radius: 2px;
    background: var(--accent);
    animation: bar 0.9s ease-in-out infinite;
    transition: background 0.4s ease;
  }
  .bars.paused > span {
    animation: none;
    transform: scaleY(0.35);
    opacity: 0.6;
  }
  @keyframes bar {
    0%,
    100% {
      transform: scaleY(1);
    }
    50% {
      transform: scaleY(0.35);
    }
  }

  /* ---- notifikasi volume ---- */
  .track-bar {
    flex: 1;
    height: 6px;
    border-radius: 3px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.2);
  }
  .fill {
    display: block;
    height: 6px;
    border-radius: 3px;
    background: var(--tint, #60cdff);
  }
  .fill.muted-fill {
    background: #7d838c;
  }
  .fill.sun {
    background: #ffd166;
  }

  /* ---- baterai ---- */
  .battery {
    gap: 10px;
    padding: 0 16px 0 14px;
    font-size: 13px;
  }
  .grow {
    flex: 1;
  }
  .pct {
    font-variant-numeric: tabular-nums;
  }
  .green {
    color: #30d158;
  }
  .red {
    color: #ff6961;
  }
  .low {
    gap: 14px;
    padding: 0 22px;
    font-size: 13px;
  }
  .low-text {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .glyph {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .glyph-body {
    width: 28px;
    height: 14px;
    box-sizing: border-box;
    padding: 1.5px;
    border-radius: 4px;
    border: 1.5px solid rgba(var(--fg-rgb, 255, 255, 255), 0.5);
    display: flex;
  }
  .glyph-body > span {
    border-radius: 2px;
  }
  .glyph-cap {
    width: 2px;
    height: 5px;
    border-radius: 1px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.5);
  }

  /* ---- panel terbuka ---- */
  .panel {
    box-sizing: border-box;
    padding: 12px 20px 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .tabs {
    position: relative;
    display: flex;
    justify-content: center;
    gap: 2px;
    padding-bottom: 10px;
    border-bottom: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.12);
  }
  .tab {
    position: relative;
    width: 30px;
    height: 30px;
    border-radius: 15px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-2, #aeb3bb);
  }
  .tab:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
  }
  .tab.on {
    color: var(--fg, #fff);
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.22);
  }
  .tip {
    position: absolute;
    top: 36px;
    left: 50%;
    transform: translateX(-50%) translateY(-4px);
    padding: 4px 8px;
    border-radius: 8px;
    background: var(--fg, #fff);
    color: var(--island-bg, #000);
    font-size: 11px;
    font-weight: 600;
    white-space: nowrap;
    pointer-events: none;
    opacity: 0;
    transition:
      opacity 0.15s ease,
      transform 0.15s ease;
    z-index: 2;
  }
  .tab:hover .tip,
  .tab:focus-visible .tip {
    opacity: 1;
    transform: translateX(-50%);
  }

  @media (prefers-reduced-motion: reduce) {
    .island:not(.open):hover,
    .island:not(.open):active {
      transform: none;
    }
    .track.run,
    .bars > span {
      animation: none;
    }
  }
</style>
