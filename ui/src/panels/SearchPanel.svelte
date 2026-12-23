<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import AppIcon from '../components/AppIcon.svelte';
  import { openPath, revealPath } from '../modules/tools.svelte';

  interface Hit {
    name: string;
    path: string;
    kind: 'app' | 'folder' | 'file';
    parent: string;
  }

  let { ondone }: { ondone: () => void } = $props();

  let query = $state('');
  let hits = $state<Hit[]>([]);
  let selected = $state(0);
  let indexed = $state(0);
  let input = $state<HTMLInputElement | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;

  const KIND_LABEL = { app: 'Aplikasi', folder: 'Folder', file: 'File' } as const;

  function search() {
    clearTimeout(timer);
    timer = setTimeout(async () => {
      hits = query.trim() ? await invoke<Hit[]>('search_query', { query }).catch(() => []) : [];
      selected = 0;
    }, 60);
  }

  function open(h: Hit, reveal = false) {
    (reveal ? revealPath(h.path) : openPath(h.path));
    ondone();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      selected = Math.min(selected + 1, hits.length - 1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      selected = Math.max(selected - 1, 0);
    } else if (e.key === 'Enter' && hits[selected]) {
      e.preventDefault();
      open(hits[selected], e.ctrlKey);
    }
  }

  $effect(() => {
    const el = document.querySelector<HTMLElement>(`[data-hit="${selected}"]`);
    el?.scrollIntoView({ block: 'nearest' });
  });

  onMount(() => {
    input?.focus();
    invoke<number>('search_ready').then((n) => (indexed = n)).catch(() => {});
  });
</script>

<div class="box">
  <svg class="glass" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>
  <input
    bind:this={input}
    bind:value={query}
    class="input"
    placeholder="Cari aplikasi, file, atau folder…"
    aria-label="Cari"
    oninput={search}
    onkeydown={onKey}
    spellcheck="false"
  />
  {#if query}<button class="clear" aria-label="Hapus pencarian" onclick={() => ((query = ''), (hits = []), input?.focus())}>×</button>{/if}
</div>

{#if hits.length}
  <div class="results" role="listbox" aria-label="Hasil pencarian">
    {#each hits as h, i (h.path)}
      <button
        class={['hit', i === selected && 'sel']}
        role="option"
        aria-selected={i === selected}
        data-hit={i}
        title={h.path}
        onmouseenter={() => (selected = i)}
        onclick={() => open(h)}
        oncontextmenu={(e) => (e.preventDefault(), open(h, true))}
      >
        <AppIcon path={h.path} name={h.name} size={24} />
        <span class="text">
          <span class="name">{h.name}</span>
          <span class="sub">{KIND_LABEL[h.kind]}{h.kind !== 'app' && h.parent ? ` · ${h.parent}` : ''}</span>
        </span>
        {#if i === selected}<span class="enter" aria-hidden="true">↵</span>{/if}
      </button>
    {/each}
  </div>
  <p class="hint">↑↓ pilih · Enter buka · Ctrl+Enter atau klik kanan: tampilkan di folder</p>
{:else if query.trim()}
  <p class="empty">Tidak ada yang cocok dengan “{query}”.</p>
{:else}
  <p class="empty">
    Ketik untuk mencari aplikasi di Start Menu dan file di Desktop, Dokumen, Unduhan, Gambar, Musik, dan Video.
    {#if indexed}<br /><span class="count">{indexed.toLocaleString('id-ID')} item terindeks · Ctrl+Alt+F membuka pencarian dari mana saja</span>{/if}
  </p>
{/if}

<style>
  .box {
    position: relative;
    display: flex;
    align-items: center;
    height: 48px;
    padding: 0 12px 0 44px;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    border: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.1);
  }
  .box:focus-within {
    border-color: color-mix(in srgb, var(--tint, #60cdff) 70%, transparent);
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--tint, #60cdff) 15%, transparent);
  }
  .glass {
    position: absolute;
    left: 15px;
    color: var(--fg-2, #aeb3bb);
  }
  .input {
    all: unset;
    flex: 1;
    min-width: 0;
    height: 100%;
    font-size: 16px;
    color: var(--fg, #fff);
  }
  .input::placeholder {
    color: var(--fg-3, #8b919a);
  }
  .clear {
    width: 24px;
    height: 24px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 16px;
    color: var(--fg-2, #aeb3bb);
  }
  .clear:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
  }
  .results {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 340px;
    margin-top: 10px;
    overflow-y: auto;
    overflow-x: hidden;
  }
  .hit {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 10px;
    border-radius: 12px;
    text-align: left;
  }
  .hit.sel {
    background: color-mix(in srgb, var(--tint, #60cdff) 22%, transparent);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .name {
    font-size: 13px;
    font-weight: 600;
    color: var(--fg, #fff);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub {
    font-size: 11px;
    color: var(--fg-3, #8b919a);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .enter {
    font-size: 13px;
    color: var(--fg-2, #aeb3bb);
  }
  .hint,
  .empty {
    margin: 10px 2px 0;
    font-size: 11px;
    line-height: 1.5;
    color: var(--fg-3, #8b919a);
  }
  .count {
    color: var(--fg-2, #aeb3bb);
  }
</style>
