<script lang="ts">
  import { onMount } from 'svelte';
  import {
    ago,
    clearClips,
    copyClip,
    deleteClip,
    listClips,
    onClipboardUpdate,
    pinClip,
    previewClip,
    type ClipItem,
  } from '../modules/clipboard';

  let items = $state<ClipItem[]>([]);
  let previews = $state<Record<number, string | null>>({});
  let copiedId = $state<number | null>(null);
  let copiedTimer: ReturnType<typeof setTimeout> | undefined;

  // Pratinjau gambar dimuat hanya saat dibutuhkan.
  $effect(() => {
    for (const item of items) {
      if (item.kind === 'image' && !(item.id in previews)) {
        previews[item.id] = null;
        previewClip(item.id).then((url) => (previews[item.id] = url));
      }
    }
  });

  async function copy(item: ClipItem) {
    try {
      await copyClip(item.id);
      copiedId = item.id;
      clearTimeout(copiedTimer);
      copiedTimer = setTimeout(() => (copiedId = null), 1500);
    } catch {
      // diabaikan: clipboard sedang dipakai aplikasi lain
    }
  }

  onMount(() => {
    listClips().then((list) => (items = list));
    let unlisten: (() => void) | undefined;
    onClipboardUpdate((list) => (items = list)).then((fn) => (unlisten = fn));
    return () => {
      unlisten?.();
      clearTimeout(copiedTimer);
    };
  });
</script>

<div class="head">
  <span class="h">Riwayat clipboard</span>
  {#if items.some((i) => !i.pinned)}<button class="link" onclick={clearClips}>Hapus semua</button>{/if}
</div>
<div class="list">
  {#each items as item (item.id)}
    <div class="item">
      <button class="main" onclick={() => copy(item)} title="Salin lagi">
        {#if item.kind === 'image'}
          {#if previews[item.id]}
            <img class="thumb" src={previews[item.id]} alt="" />
          {:else}
            <span class="thumb kind">IMG</span>
          {/if}
        {:else}
          <span class="thumb kind">T</span>
        {/if}
        <span class="text">{item.text}</span>
        <span class={['meta', copiedId === item.id && 'copied']}>{copiedId === item.id ? 'Disalin' : ago(item.at)}</span>
      </button>
      <button class={['icon', item.pinned && 'on']} aria-label={item.pinned ? 'Lepas sematan' : 'Sematkan'} aria-pressed={item.pinned} onclick={() => pinClip(item.id, !item.pinned)}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill={item.pinned ? 'currentColor' : 'none'} stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 17v5M9 10.8V4h6v6.8l3 3.2H6z" /></svg>
      </button>
      <button class="icon" aria-label="Hapus" onclick={() => deleteClip(item.id)}>×</button>
    </div>
  {:else}
    <p class="muted">Salin teks atau gambar (Ctrl+C); riwayatnya muncul di sini. Disimpan di memori saja, tidak ke disk.</p>
  {/each}
</div>

<style>
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 28px;
    margin-bottom: 6px;
  }
  .h {
    font-size: 14px;
    font-weight: 600;
  }
  .link {
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
  }
  .link:hover {
    color: var(--fg, #fff);
  }
  .muted {
    margin: 0;
    color: var(--fg-2, #aeb3bb);
    font-size: 12px;
    line-height: 1.5;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 250px;
    overflow-y: auto;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 2px;
    border-radius: 12px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    padding-right: 4px;
  }
  .item:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.13);
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 4px 6px 8px;
  }
  .thumb {
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: 7px;
    object-fit: cover;
  }
  .kind {
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.14);
    font-size: 10px;
    font-weight: 700;
  }
  .text {
    flex: 1;
    min-width: 0;
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta {
    flex: none;
    font-size: 11px;
    color: var(--fg-2, #aeb3bb);
  }
  .meta.copied {
    color: #30d158;
    font-weight: 600;
  }
  .icon {
    flex: none;
    width: 26px;
    height: 26px;
    border-radius: 13px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-3, #8a9099);
  }
  .icon:hover {
    color: var(--fg, #fff);
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
  }
  .icon.on {
    color: var(--tint, #60cdff);
  }
</style>
