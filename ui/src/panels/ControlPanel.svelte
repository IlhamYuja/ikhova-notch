<script lang="ts">
  import { onMount } from 'svelte';
  import { getMixer, setMicMute, setVolume, throttle } from '../modules/audio';
  import { listDisplays, setBrightness, type Display } from '../modules/system';
  import { THEMES, theme } from '../modules/theme.svelte';
  import { displaySettings, setDisplay, type DisplaySettings } from '../modules/wellbeing';
  import { controlAction, controlState, setBatterySaver, setDarkMode, setHotspot, setRadio, type ControlAction, type ControlState } from '../modules/wellbeing';

  /** Volume master terbaru dari event (tombol keyboard ikut menggerakkan slider). */
  let { master, onmixer }: { master: { level: number; muted: boolean }; onmixer: () => void } = $props();

  let ctl = $state<ControlState | null>(null);
  let output = $state('');
  let micMuted = $state<boolean | null>(null);
  let display = $state<Display | null>(null);
  let volume = $state(0);
  let busy = $state<string | null>(null);
  let screens = $state<DisplaySettings | null>(null);

  async function chooseDisplay(mode: string) {
    screens = (await setDisplay(mode)) ?? screens;
  }
  let error = $state('');

  const sendVolume = throttle((v: number) => setVolume(v));
  const sendBrightness = throttle((id: string, v: number) => setBrightness(id, v), 120);

  $effect(() => {
    volume = master.level;
  });

  async function refresh() {
    ctl = await controlState();
    const mixer = await getMixer();
    output = mixer?.devices.find((d) => d.isDefault)?.name ?? '';
    micMuted = mixer?.micMuted ?? null;
  }

  async function toggleRadio(kind: 'wifi' | 'bluetooth') {
    if (!ctl || ctl[kind] === null) return;
    const next = !ctl[kind];
    busy = kind;
    error = '';
    try {
      await setRadio(kind, next);
      ctl[kind] = next;
    } catch (e) {
      error = String(e);
    } finally {
      busy = null;
    }
  }

  async function toggleDark() {
    if (!ctl) return;
    const next = !ctl.darkMode;
    try {
      await setDarkMode(next);
      ctl.darkMode = next;
    } catch (e) {
      error = String(e);
    }
  }

  async function toggleHotspot() {
    if (!ctl || ctl.hotspot === null) return;
    const next = !ctl.hotspot;
    busy = 'hotspot';
    error = '';
    try {
      await setHotspot(next);
      ctl.hotspot = next;
    } catch (e) {
      error = String(e);
    } finally {
      busy = null;
    }
  }

  async function toggleSaver() {
    if (!ctl) return;
    const next = !ctl.batterySaver;
    busy = 'saver';
    error = '';
    try {
      await setBatterySaver(next);
      // Windows butuh sesaat untuk menerapkan skema daya.
      await new Promise((r) => setTimeout(r, 600));
      ctl = await controlState();
      if (next && !ctl.batterySaver && ctl.plugged) {
        error = 'Hemat daya akan aktif otomatis saat charger dicabut.';
      }
    } catch (e) {
      error = String(e);
    } finally {
      busy = null;
    }
  }

  function toggleMic() {
    if (micMuted === null) return;
    micMuted = !micMuted;
    setMicMute(micMuted);
  }

  function run(action: ControlAction) {
    error = '';
    controlAction(action).catch((e) => (error = String(e)));
  }

  onMount(() => {
    refresh();
    listDisplays().then((d) => (display = d[0] ?? null));
    displaySettings().then((d) => (screens = d));
  });

  const tiles: { id: ControlAction; label: string; icon: string }[] = [
    { id: 'cast', label: 'Cast', icon: 'M2 16a6 6 0 0 1 6 6M2 12a10 10 0 0 1 10 10M2 20h.01M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-6' },
    { id: 'project', label: 'Proyeksikan', icon: 'M3 4h18v12H3zM8 20h8M12 16v4' },
    { id: 'nearby', label: 'Berbagi', icon: 'M4 12v7a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-7M16 6l-4-4-4 4M12 2v13' },
    { id: 'nightlight', label: 'Lampu malam', icon: 'M12 3v1M12 20v1M4.2 4.2l.7.7M19.1 19.1l.7.7M3 12h1M20 12h1M4.2 19.8l.7-.7M19.1 4.9l.7-.7M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0' },
    { id: 'focus', label: 'Fokus', icon: 'M12 22a10 10 0 1 1 0-20 10 10 0 0 1 0 20zM12 18a6 6 0 1 1 0-12 6 6 0 0 1 0 12zM12 14a2 2 0 1 1 0-4 2 2 0 0 1 0 4z' },
    { id: 'airplane', label: 'Mode pesawat', icon: 'M17.8 19.2 16 11l3.5-3.5C21 6 21.5 4 21 3c-1-.5-3 0-4.5 1.5L13 8 4.8 6.2c-.5-.1-.9.1-1.1.5l-.3.5c-.2.5-.1 1 .3 1.3L9 12l-2 3H4l-1 1 3 2 2 3 1-1v-3l3-2 3.5 5.3c.3.4.8.5 1.3.3l.5-.2c.4-.3.6-.7.5-1.2z' },
    { id: 'lock', label: 'Kunci layar', icon: 'M5 11h14v10H5zM8 11V7a4 4 0 0 1 8 0v4' },
  ];
</script>

{#snippet icon(d: string, size = 20)}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path {d} /></svg>
{/snippet}

<div class="cc">
  <div class="sliders">
    <div class="block">
      <div class="block-head">
        {@render icon('M11 5 6 9H3v6h3l5 4zM15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13', 16)}
        <span class="grow">Volume</span>
        <span class="num">{volume}%</span>
      </div>
      <input class="slider" type="range" min="0" max="100" value={volume} style:--p={(volume) / 100} aria-label="Volume" oninput={(e) => sendVolume((volume = Number(e.currentTarget.value)))} />
      <button class="device" onclick={onmixer} title="Buka Mixer untuk mengganti perangkat">
        <span class="ellipsis">{output || 'Perangkat output'}</span>
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" aria-hidden="true"><path d="m9 6 6 6-6 6" /></svg>
      </button>
    </div>
    {#if display}
      <div class="block">
        <div class="block-head">
          {@render icon('M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4', 16)}
          <span class="grow">Kecerahan</span>
          <span class="num">{display.level}%</span>
        </div>
        <input class="slider sun" type="range" min="0" max="100" value={display.level} style:--p={(display.level) / 100} aria-label="Kecerahan" oninput={(e) => display && sendBrightness(display.id, (display.level = Number(e.currentTarget.value)))} />
      </div>
    {/if}
  </div>

  <div class="toggles">
    <button class={['toggle', ctl?.wifi && 'on']} aria-pressed={!!ctl?.wifi} disabled={ctl?.wifi === null || busy === 'wifi'} onclick={() => toggleRadio('wifi')}>
      {@render icon('M2 8.8a15 15 0 0 1 20 0M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 19.5h.01')}
      <span>Wi-Fi</span>
    </button>
    <button class={['toggle', ctl?.bluetooth && 'on']} aria-pressed={!!ctl?.bluetooth} disabled={ctl?.bluetooth === null || busy === 'bluetooth'} onclick={() => toggleRadio('bluetooth')}>
      {@render icon('m7 7 10 10-5 5V2l5 5L7 17')}
      <span>Bluetooth</span>
    </button>
    <button class={['toggle', micMuted === false && 'on']} aria-pressed={micMuted === false} disabled={micMuted === null} onclick={toggleMic}>
      {@render icon(micMuted ? 'M9 9v2a3 3 0 0 0 5.1 2.1M15 9.3V6a3 3 0 0 0-5.9-.7M5 11a7 7 0 0 0 11.7 5.2M19 11a7 7 0 0 1-.3 2M12 18v3M4 4l16 16' : 'M9 6a3 3 0 0 1 6 0v5a3 3 0 0 1-6 0zM5 11a7 7 0 0 0 14 0M12 18v3')}
      <span>Mikrofon</span>
    </button>
    <button class={['toggle', ctl?.darkMode && 'on']} aria-pressed={!!ctl?.darkMode} onclick={toggleDark}>
      {@render icon('M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9')}
      <span>Mode gelap</span>
    </button>
    <button class={['toggle', ctl?.hotspot && 'on']} aria-pressed={!!ctl?.hotspot} disabled={ctl?.hotspot === null || busy === 'hotspot'} title={ctl?.hotspot === null ? 'Hotspot butuh koneksi internet yang bisa dibagikan' : ''} onclick={toggleHotspot}>
      {@render icon('M12 12h.01M8.5 8.5a5 5 0 0 0 0 7M15.5 8.5a5 5 0 0 1 0 7M5.6 5.6a9 9 0 0 0 0 12.8M18.4 5.6a9 9 0 0 1 0 12.8')}
      <span>Hotspot</span>
    </button>
    <button class={['toggle', ctl?.batterySaver && 'on']} aria-pressed={!!ctl?.batterySaver} disabled={busy === 'saver'} onclick={toggleSaver}>
      {@render icon('M3 8h15a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1zM22 11v2M7 10l-1 2h3l-1 2')}
      <span>Hemat daya</span>
    </button>
  </div>
</div>

<div class="grid">
  {#each tiles as t (t.id)}
    <button class="tile" onclick={() => run(t.id)}>
      {@render icon(t.icon, 18)}
      <span>{t.label}</span>
    </button>
  {/each}
  <button class="tile" onclick={() => run('settings')}>
    {@render icon('M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z', 18)}
    <span>Pengaturan</span>
  </button>
</div>
<div class="themes">
  <span class="themes-label">Tema Ikhova Notch</span>
  <div class="swatches" role="radiogroup" aria-label="Tema Ikhova Notch">
    {#each THEMES as t (t.id)}
      <button
        class={['swatch', theme.current.id === t.id && 'on']}
        role="radio"
        aria-checked={theme.current.id === t.id}
        aria-label={t.name}
        title={t.name}
        style:--sw-bg={t.bg}
        style:--sw-tint={t.tint}
        onclick={() => theme.set(t.id)}
      ><i></i></button>
    {/each}
  </div>
  <span class="theme-name">{theme.current.name}</span>
</div>
{#if screens}
  <div class="themes">
    <span class="themes-label">Tampilkan di</span>
    <div class="seg" role="radiogroup" aria-label="Layar island">
      {#each [{ mode: 'primary', label: 'Layar utama' }, ...screens.displays.filter((d) => !d.primary).map((d) => ({ mode: d.name, label: d.label })), ...(screens.displays.length > 1 ? [{ mode: 'follow', label: 'Ikuti kursor' }] : [])] as opt (opt.mode)}
        <button role="radio" aria-checked={screens.mode === opt.mode} class={[screens.mode === opt.mode && 'on']} onclick={() => chooseDisplay(opt.mode)}>{opt.label}</button>
      {/each}
    </div>
  </div>
{/if}
{#if error}<p class="error">{error}</p>{/if}

<style>
  .cc {
    display: grid;
    grid-template-columns: minmax(0, 1.05fr) minmax(0, 1fr);
    gap: 10px;
  }
  .sliders {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .block {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
    border-radius: 18px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
    border: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.07);
  }
  .block-head {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 600;
  }
  .grow {
    flex: 1;
  }
  .num {
    font-size: 12px;
    color: var(--fg-2, #aeb3bb);
    font-variant-numeric: tabular-nums;
  }
  .slider {
    --t: 8px;
    appearance: none;
    width: 100%;
    height: 6px;
    margin: 0;
    border-radius: 3px;
    background: linear-gradient(90deg, var(--tint, #60cdff) calc(var(--t) + (100% - 2 * var(--t)) * var(--p, 0)), rgba(var(--fg-rgb, 255, 255, 255), 0.2) calc(var(--t) + (100% - 2 * var(--t)) * var(--p, 0)));
    cursor: pointer;
  }
  .slider::-webkit-slider-thumb {
    appearance: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.4);
  }
  .slider.sun {
    background: linear-gradient(90deg, #ffd166 calc(var(--t) + (100% - 2 * var(--t)) * var(--p, 0)), rgba(var(--fg-rgb, 255, 255, 255), 0.2) calc(var(--t) + (100% - 2 * var(--t)) * var(--p, 0)));
  }
  .slider:focus-visible {
    outline: 2px solid var(--tint, #60cdff);
    outline-offset: 4px;
  }
  .device {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border-radius: 10px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.07);
    font-size: 12px;
    color: var(--fg-1, #d6d9de);
  }
  .device:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
  }
  .ellipsis {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .toggles {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .toggle {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 10px;
    padding: 12px;
    border-radius: 18px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    color: var(--fg-1, #e8eaed);
    font-size: 12px;
    font-weight: 600;
    transition: background 0.2s, color 0.2s, transform 0.15s;
  }
  .toggle:hover:not(:disabled) {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.14);
  }
  .toggle:active:not(:disabled) {
    transform: scale(0.96);
  }
  .toggle.on {
    background: var(--tint, #4cc2ff);
    color: var(--on-tint, #04121c);
  }
  .toggle.on:hover {
    filter: brightness(1.08);
  }
  .toggle:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
    margin-top: 10px;
  }
  .tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 64px;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
    color: var(--fg-1, #d6d9de);
    font-size: 11px;
    font-weight: 600;
    text-align: center;
    transition: background 0.2s, transform 0.15s;
  }
  .tile:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
    color: var(--fg, #fff);
  }
  .tile:active {
    transform: scale(0.95);
  }
  .themes {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 12px;
    padding: 10px 14px;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.05);
  }
  .themes-label {
    font-size: 12px;
    font-weight: 700;
  }
  .swatches {
    display: flex;
    gap: 8px;
  }
  .swatch {
    position: relative;
    width: 26px;
    height: 26px;
    border-radius: 13px;
    background: var(--sw-bg);
    box-shadow: inset 0 0 0 1px rgba(var(--fg-rgb, 255, 255, 255), 0.25);
    transition: transform 0.15s;
  }
  .swatch i {
    position: absolute;
    right: 3px;
    bottom: 3px;
    width: 9px;
    height: 9px;
    border-radius: 5px;
    background: var(--sw-tint);
  }
  .swatch:hover {
    transform: scale(1.1);
  }
  .swatch.on {
    box-shadow:
      0 0 0 2px var(--island-bg, #000),
      0 0 0 4px var(--sw-tint);
  }
  .theme-name {
    margin-left: auto;
    font-size: 11px;
    color: var(--fg-2, #aeb3bb);
  }
  .seg {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    padding: 3px;
    border-radius: 12px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.07);
  }
  .seg button {
    height: 26px;
    padding: 0 10px;
    border-radius: 9px;
    display: flex;
    align-items: center;
    font-size: 11px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
  }
  .seg button.on {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.18);
    color: var(--fg, #fff);
  }
  .error {
    margin: 8px 0 0;
    font-size: 12px;
    color: #ff6961;
  }
</style>
