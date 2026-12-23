<script lang="ts">
  import AppIcon from '../components/AppIcon.svelte';
  import Thumb from '../components/Thumb.svelte';
  /** Jenis file yang punya thumbnail Windows (gambar, video, cover lagu). */
  const THUMB_EXT = new Set(['PNG', 'JPG', 'JPEG', 'GIF', 'BMP', 'WEBP', 'HEIC', 'MP4', 'MOV', 'MKV', 'AVI', 'WEBM', 'MP3', 'M4A', 'FLAC']);
  import { copyFiles, dragOut, formatSize, openPath, revealPath, tools, type ShelfFile } from '../modules/tools.svelte';

  let copied = $state('');
  let start: { x: number; y: number; path: string } | null = null;

  // Seret keluar: mulai drag OLE bila pointer bergerak > 6 px dari titik tekan.
  function onDown(e: PointerEvent, f: ShelfFile) {
    if (e.button !== 0) return;
    start = { x: e.clientX, y: e.clientY, path: f.path };
  }
  function onMove(e: PointerEvent) {
    if (!start) return;
    if (Math.hypot(e.clientX - start.x, e.clientY - start.y) > 6) {
      const path = start.path;
      start = null;
      dragOut([path]);
    }
  }
  function onUp() {
    start = null;
  }

  async function copy(f: ShelfFile) {
    try {
      await copyFiles([f.path]);
      copied = f.path;
      setTimeout(() => (copied = ''), 1200);
    } catch {
      // clipboard sedang dipakai
    }
  }
</script>

<svelte:window onpointermove={onMove} onpointerup={onUp} />

<div class="head">
  <span class="h">File shelf</span>
  <span class="muted grow">{tools.shelf.length} file · penyimpanan sementara</span>
  {#if tools.shelf.length > 0}<button class="link" onclick={() => tools.clearShelf()}>Kosongkan</button>{/if}
</div>

{#if tools.shelf.length > 0}
  <div class="grid">
    {#each tools.shelf as f (f.path)}
      <div class={['card', !f.exists && 'missing']}>
        <button class="main" title="{f.path}&#10;Seret keluar untuk memindahkan · klik dua kali untuk membuka" onpointerdown={(e) => onDown(e, f)} ondblclick={() => openPath(f.path)}>
          {#if f.exists && THUMB_EXT.has(f.ext)}
            <span class="icon thumb"><Thumb path={f.path} label={f.ext.slice(0, 4)} size={96} /></span>
          {:else if f.exists}
            <span class="icon file"><AppIcon path={f.path} name={f.ext} size={32} /></span>
          {:else}
            <span class="icon">{f.ext.slice(0, 4)}</span>
          {/if}
          <span class="fname">{f.name}</span>
          <span class="muted small">{!f.exists ? 'Tidak ditemukan' : copied === f.path ? 'Disalin' : f.ext === 'FOLDER' ? 'Folder' : formatSize(f.size)}</span>
        </button>
        <span class="actions">
          <button aria-label="Salin {f.name}" title="Salin (tempel dengan Ctrl+V)" onclick={() => copy(f)}>
            <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><rect x="9" y="9" width="11" height="11" rx="2" /><path d="M5 15V5a2 2 0 0 1 2-2h8" /></svg>
          </button>
          <button aria-label="Tampilkan {f.name} di folder" title="Tampilkan di folder" onclick={() => revealPath(f.path)}>
            <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>
          </button>
          <button aria-label="Hapus {f.name} dari shelf" title="Hapus dari shelf" onclick={() => tools.removeFromShelf(f.path)}>×</button>
        </span>
      </div>
    {/each}
  </div>
{/if}

<div class="drop">
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#60cdff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3v12M7 10l5 5 5-5M5 21h14" /></svg>
  Seret file ke island untuk menyimpan, seret keluar untuk memindahkan
</div>

<style>
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 28px;
    margin-bottom: 8px;
  }
  .h {
    font-size: 14px;
    font-weight: 600;
  }
  .grow {
    flex: 1;
  }
  .muted {
    font-size: 12px;
    color: var(--fg-2, #aeb3bb);
  }
  .small {
    font-size: 11px;
  }
  .link {
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
  }
  .link:hover {
    color: var(--fg, #fff);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
    max-height: 200px;
    overflow-y: auto;
  }
  .card {
    position: relative;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
  }
  .card:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.13);
  }
  .card.missing {
    opacity: 0.5;
  }
  .main {
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px;
    cursor: grab;
    text-align: left;
  }
  .icon {
    width: 34px;
    height: 40px;
    border-radius: 7px;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    padding-bottom: 5px;
    box-sizing: border-box;
    font-size: 9px;
    font-weight: 700;
  }
  .icon:not(.thumb):not(.file) {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
    color: var(--fg-1, #d6d9de);
  }
  .icon.file {
    width: auto;
    align-items: center;
    justify-content: flex-start;
    padding: 0;
  }
  .icon.thumb {
    position: relative;
    padding: 0;
    align-items: center;
    overflow: hidden;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
  }
  .fname {
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .actions {
    position: absolute;
    top: 6px;
    right: 6px;
    display: flex;
    gap: 2px;
    opacity: 0;
  }
  .card:hover .actions,
  .actions:focus-within {
    opacity: 1;
  }
  .actions button {
    width: 24px;
    height: 24px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, var(--island-bg, #14161c) 88%, transparent);
    box-shadow: 0 0 0 1px rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    color: var(--fg-1, #d6d9de);
    font-size: 14px;
  }
  .actions button:hover {
    color: var(--fg, #fff);
    background: var(--island-bg, #14161c);
  }
  .drop {
    margin-top: 10px;
    height: 46px;
    border-radius: 16px;
    border: 1.5px dashed rgba(var(--fg-rgb, 255, 255, 255), 0.3);
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    font-size: 12px;
    color: var(--fg-2, #c9ced6);
  }
</style>
