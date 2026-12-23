<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import { clockText } from '../modules/timer.svelte';
  import Thumb from '../components/Thumb.svelte';
  import { setText } from '../modules/system';
  import {
    fileName,
    openPath,
    revealPath,
    tools,
    type RecordAudio,
    wallpaperMonitorCount,
    wallpaperNext,
    wallpaperPickFolder,
    wallpaperPickImage,
    wallpaperSettings,
    wallpaperUpdate,
    type WallpaperChange,
    type WallpaperSettings,
  } from '../modules/tools.svelte';

  let { now, oncapture }: { now: number; oncapture: (action: () => void) => void } = $props();

  let wp = $state<WallpaperSettings | null>(null);
  let wpBusy = $state(false);
  let wpMessage = $state('');
  let monitors = $state(1);
  let copied = $state('');

  const recElapsed = $derived(tools.recording ? now - tools.recording.startedAt : 0);

  async function nextWallpaper() {
    wpBusy = true;
    wpMessage = '';
    try {
      const name = await wallpaperNext();
      wpMessage = `Dipasang: ${name}`;
      wp = await wallpaperSettings();
    } catch (e) {
      wpMessage = String(e);
    } finally {
      wpBusy = false;
    }
  }

  async function pickFolder() {
    const folder = await wallpaperPickFolder().catch(() => null);
    if (folder) {
      wp = await wallpaperSettings();
      await nextWallpaper();
    }
  }

  async function change(field: 'source' | 'interval', value: string) {
    wp = await wallpaperUpdate({ [field]: value }).catch(() => wp);
  }

  async function update(c: WallpaperChange) {
    wp = await wallpaperUpdate(c).catch(() => wp);
  }

  async function pickImage(which: 'day' | 'night') {
    wpMessage = '';
    wp = await wallpaperPickImage(which).catch((e) => {
      wpMessage = String(e);
      return wp;
    });
  }

  async function copyColor(hex: string) {
    await setText(hex);
    copied = hex;
    setTimeout(() => (copied = ''), 1200);
  }

  onMount(async () => {
    wp = await wallpaperSettings().catch(() => null);
    monitors = await wallpaperMonitorCount();
  });
  const AUDIO_MODES: [RecordAudio, string][] = [
    ['none', 'Tanpa suara'],
    ['system', 'Audio'],
    ['both', 'Audio + mic'],
  ];
</script>

<div class="tiles">
  <button class="tile" onclick={() => oncapture(() => tools.screenshot())} disabled={tools.busy}>
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2" /><circle cx="12" cy="12" r="3" /></svg>
    <span class="name">Layar penuh</span>
    <span class="hint">Ctrl+Alt+S</span>
  </button>
  <button class="tile" onclick={() => oncapture(() => tools.screenshotArea())}>
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-dasharray="3 3" aria-hidden="true"><rect x="4" y="5" width="16" height="14" rx="2" /></svg>
    <span class="name">Area / jendela</span>
    <span class="hint">Ctrl+Alt+A</span>
  </button>
  <button class={['tile', tools.recording && 'rec']} onclick={() => oncapture(() => tools.toggleRecording())}>
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="#ff6961" stroke-width="2" aria-hidden="true"><circle cx="12" cy="12" r="9" />{#if tools.recording}<rect x="9" y="9" width="6" height="6" rx="1" fill="#ff6961" />{:else}<circle cx="12" cy="12" r="4" fill="#ff6961" />{/if}</svg>
    <span class="name">{tools.recording ? 'Hentikan' : 'Rekam layar'}</span>
    <span class="hint">{tools.recording ? clockText(recElapsed) : 'Ctrl+Alt+R'}</span>
  </button>
  <button class="tile" onclick={() => oncapture(() => tools.openPicker())}>
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="m14 7 3 3M5 16l9-9 3-3a2.1 2.1 0 0 1 3 3l-3 3-9 9H5z" /></svg>
    <span class="name">Color picker</span>
    <span class="hint">Ctrl+Alt+C</span>
  </button>
</div>

<button class="pdf-btn" onclick={() => invoke('pdf_window_open').catch(() => {})}>
  <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" /><path d="M14 3v6h6M8 15c1.5-2 3-2 4 0s2.5 2 4 0" /></svg>
  <span class="pdf-text">
    <span class="pdf-title">Alat PDF</span>
    <span class="pdf-sub">Tanda tangan, gambar, QR, teks · Word ↔ PDF</span>
  </span>
  <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" aria-hidden="true"><path d="m9 6 6 6-6 6" /></svg>
</button>

<div class="rec-opt">
  <span class="rec-label">Suara rekaman</span>
  <span class="rec-seg" role="radiogroup" aria-label="Suara rekaman layar">
    {#each AUDIO_MODES as [mode, label] (mode)}
      <button
        role="radio"
        aria-checked={tools.recordAudio === mode}
        class={[tools.recordAudio === mode && 'on']}
        disabled={!!tools.recording}
        title={tools.recording ? 'Berlaku untuk rekaman berikutnya' : ''}
        onclick={() => tools.setRecordAudio(mode)}>{label}</button
      >
    {/each}
  </span>
</div>

{#if tools.colors.length > 0}
  <div class="colors" aria-label="Warna terakhir">
    {#each tools.colors as hex (hex)}
      <button class="color" title="Salin {hex}" onclick={() => copyColor(hex)}>
        <span class="dot" style:background={hex}></span>{copied === hex ? 'Disalin' : hex}
      </button>
    {/each}
  </div>
{/if}

<div class="section">
  <div class="head">
    <span class="h">Wallpaper</span>
    {#if wp}
      <span class="seg" role="group" aria-label="Sumber wallpaper">
        <button class={[wp.source === 'folder' && 'on']} aria-pressed={wp.source === 'folder'} onclick={() => change('source', 'folder')}>Folder</button>
        <button class={[wp.source === 'bing' && 'on']} aria-pressed={wp.source === 'bing'} onclick={() => change('source', 'bing')}>Bing harian</button>
      </span>
    {/if}
  </div>
  {#if wp}
    <div class="wp-row">
      {#if wp.source === 'folder'}
        <button class="chip grow" onclick={pickFolder} title={wp.folder ?? ''}>
          {wp.folder ? fileName(wp.folder) : 'Pilih folder…'}
        </button>
      {:else}
        <span class="chip grow static">Gambar hari ini dari Bing</span>
      {/if}
      <select class="chip" aria-label="Ganti otomatis" title={wp.schedule ? 'Nonaktif selama jadwal siang/malam aktif' : ''} disabled={wp.schedule} value={wp.interval} onchange={(e) => change('interval', (e.currentTarget as HTMLSelectElement).value)}>
        <option value="off">Manual</option>
        <option value="30m">Tiap 30 mnt</option>
        <option value="1h">Tiap 1 jam</option>
        <option value="1d">Tiap hari</option>
      </select>
      <button class="primary" onclick={nextWallpaper} disabled={wpBusy || (wp.source === 'folder' && !wp.folder)}>
        {wpBusy ? '…' : 'Berikutnya'}
      </button>
    </div>
    <div class="wp-opts">
      <button class={['opt', wp.perMonitor && 'on']} role="switch" aria-checked={wp.perMonitor} onclick={() => update({ perMonitor: !wp?.perMonitor })}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><rect x="2" y="4" width="9" height="12" rx="1.5" /><rect x="13" y="4" width="9" height="12" rx="1.5" /><path d="M6.5 20h0M17.5 20h0" /></svg>
        <span class="grow">Beda tiap monitor <span class="muted">· {monitors} monitor</span></span>
        <span class={['switch', wp.perMonitor && 'on']} aria-hidden="true"><span></span></span>
      </button>
      <button class={['opt', wp.schedule && 'on']} role="switch" aria-checked={wp.schedule} onclick={() => update({ schedule: !wp?.schedule })}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9" /></svg>
        <span class="grow">Jadwal siang/malam</span>
        <span class={['switch', wp.schedule && 'on']} aria-hidden="true"><span></span></span>
      </button>
    </div>
    {#if wp.schedule}
      <div class="slots">
        {#each [{ key: 'day', label: 'Siang', time: wp.dayStart, image: wp.dayImage }, { key: 'night', label: 'Malam', time: wp.nightStart, image: wp.nightImage }] as slot (slot.key)}
          <div class="slot">
            <span class="slot-label">
              {#if slot.key === 'day'}
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#ffd166" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></svg>
              {:else}
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#a5b4fc" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9" /></svg>
              {/if}
              {slot.label} mulai
            </span>
            <input
              class="time"
              type="time"
              aria-label="Jam mulai {slot.label.toLowerCase()}"
              value={slot.time}
              onchange={(e) => update(slot.key === 'day' ? { dayStart: e.currentTarget.value } : { nightStart: e.currentTarget.value })}
            />
            <button class="chip grow" title={slot.image ?? ''} onclick={() => pickImage(slot.key as 'day' | 'night')}>
              {slot.image ? fileName(slot.image) : 'Pilih gambar…'}
            </button>
          </div>
        {/each}
      </div>
    {/if}
    {#if wpMessage}<p class="muted">{wpMessage}</p>{/if}
  {/if}
</div>

{#if tools.captures.length > 0}
  <div class="section">
    <div class="head"><span class="h">Tangkapan terakhir</span></div>
    <div class="captures">
      {#each tools.captures as c (c.at)}
        <button class="capture" title={c.path ? 'Buka · klik kanan: tampilkan di folder' : 'Ada di clipboard'} onclick={() => c.path && openPath(c.path)} oncontextmenu={(e) => (e.preventDefault(), c.path && revealPath(c.path))}>
          <Thumb path={c.path} preview={c.preview} label={c.kind === 'video' ? 'MP4' : 'PNG'} />
        </button>
      {/each}
    </div>
  </div>
{/if}

<style>
  .tiles {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
  }
  .tile {
    height: 88px;
    border-radius: 18px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 5px;
  }
  .tile:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.15);
  }
  .tile:disabled {
    opacity: 0.6;
  }
  .tile.rec {
    background: rgba(255, 69, 58, 0.22);
  }
  .name {
    font-size: 12px;
    font-weight: 600;
  }
  .hint {
    font-size: 11px;
    color: var(--fg-2, #aeb3bb);
    font-variant-numeric: tabular-nums;
  }
  .pdf-btn {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 8px;
    padding: 10px 14px;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
    color: var(--fg, #fff);
    text-align: left;
  }
  .pdf-btn:hover {
    filter: brightness(1.12);
  }
  .pdf-text {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .pdf-title {
    font-size: 13px;
    font-weight: 700;
  }
  .pdf-sub {
    font-size: 11px;
    color: var(--fg-2, #aeb3bb);
  }
  .rec-opt {
    margin-top: 8px;
  }
  .rec-opt {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .rec-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
    white-space: nowrap;
  }
  .rec-seg {
    flex: 1;
    display: flex;
    padding: 3px;
    gap: 3px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
  }
  .rec-seg button {
    all: unset;
    flex: 1;
    text-align: center;
    padding: 6px 8px;
    border-radius: 11px;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
    cursor: pointer;
    transition: background 0.2s, color 0.2s;
  }
  .rec-seg button.on {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.16);
    color: var(--fg, #fff);
  }
  .rec-seg button:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .rec-seg button:focus-visible {
    outline: 2px solid var(--tint, #60cdff);
  }
  .opt {
    all: unset;
    box-sizing: border-box;
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
    cursor: pointer;
  }
  .opt.on {
    color: var(--fg, #fff);
  }
  .opt:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .opt:focus-visible {
    outline: 2px solid var(--tint, #60cdff);
  }
  .opt .switch {
    margin-left: auto;
    width: 30px;
    height: 18px;
    border-radius: 9px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.2);
    position: relative;
    transition: background 0.2s;
  }
  .opt .switch > span {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #fff;
    transition: transform 0.25s cubic-bezier(0.3, 1.4, 0.5, 1);
  }
  .opt .switch.on {
    background: #30d158;
  }
  .opt .switch.on > span {
    transform: translateX(12px);
  }
  .colors {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
  }
  .color {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px 0 6px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    font-size: 11px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .dot {
    width: 16px;
    height: 16px;
    border-radius: 8px;
    box-shadow: 0 0 0 1px rgba(var(--fg-rgb, 255, 255, 255), 0.25);
  }
  .section {
    margin-top: 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .h {
    font-size: 13px;
    font-weight: 600;
  }
  .muted {
    margin: 0;
    font-size: 12px;
    color: var(--fg-2, #aeb3bb);
  }
  .seg {
    display: inline-flex;
    padding: 3px;
    border-radius: 15px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
  }
  .seg button {
    height: 24px;
    padding: 0 10px;
    border-radius: 12px;
    font-size: 11px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
  }
  .seg button.on {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.2);
    color: var(--fg, #fff);
  }
  .wp-row {
    display: flex;
    gap: 8px;
  }
  .wp-opts {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 8px;
  }
  .slots {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 8px;
  }
  .slot {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .slot-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    width: 96px;
    flex-shrink: 0;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-1, #d6d9de);
  }
  .time {
    height: 34px;
    padding: 0 10px;
    border: none;
    border-radius: 17px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    color: var(--fg, #fff);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    color-scheme: inherit;
  }
  .time:focus-visible {
    outline: 2px solid var(--tint, #60cdff);
  }
  .chip {
    all: unset;
    box-sizing: border-box;
    height: 34px;
    padding: 0 12px;
    border-radius: 17px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    color-scheme: inherit;
    display: inline-flex;
    align-items: center;
  }
  .chip.static {
    cursor: default;
    color: var(--fg-1, #d6d9de);
  }
  .chip:focus-visible {
    box-shadow: 0 0 0 2px var(--tint, #60cdff);
  }
  select.chip option {
    background: var(--island-bg, #1e2128);
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .primary {
    height: 34px;
    padding: 0 14px;
    border-radius: 17px;
    background: var(--tint, #60cdff);
    color: #000;
    font-size: 12px;
    font-weight: 600;
  }
  .primary:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .captures {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 6px;
  }
  .capture {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    aspect-ratio: 16 / 10;
    border-radius: 8px;
    overflow: hidden;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    box-shadow: inset 0 0 0 1px rgba(var(--fg-rgb, 255, 255, 255), 0.14);
  }
</style>
