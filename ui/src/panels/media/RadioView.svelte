<script lang="ts">
  import { onMount } from 'svelte';
  import { player } from '../../modules/player.svelte';
  import { searchRadio, streams, type Station } from '../../modules/streams.svelte';

  let query = $state('');
  let results = $state<Station[]>([]);
  let loading = $state(false);
  let error = $state('');
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function run() {
    loading = true;
    error = '';
    try {
      results = await searchRadio(query);
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  function onInput() {
    clearTimeout(timer);
    timer = setTimeout(run, 350);
  }

  onMount(() => {
    streams.init();
    run();
  });
</script>

<input class="search" type="search" placeholder="Cari stasiun radio…" aria-label="Cari stasiun radio" bind:value={query} oninput={onInput} />

{#if streams.stations.length && !query}
  <span class="label">Favorit</span>
  <div class="list">
    {#each streams.stations as s (s.id)}{@render row(s)}{/each}
  </div>
{/if}

<span class="label">{query ? 'Hasil pencarian' : 'Populer di Indonesia'}</span>
<div class="list">
  {#if loading && !results.length}
    <p class="muted">Memuat stasiun…</p>
  {:else if error}
    <p class="muted">Gagal memuat: {error}</p>
  {/if}
  {#each results as s (s.id)}{@render row(s)}{:else}{#if !loading && !error}<p class="muted">Tidak ada stasiun.</p>{/if}{/each}
</div>

{#snippet row(s: Station)}
  <div class={['row', player.current?.path === s.id && 'active']}>
    <button class="main" onclick={() => streams.playStation(s)} title={s.url}>
      <span class="logo">
        {#if s.favicon}<img src={s.favicon} alt="" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.display = 'none')} />{/if}
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M4 10h16v10H4zM8 6l8-3M8 15h.01M14 13v4M17 13v4" /></svg>
      </span>
      <span class="text">
        <span class="name">{s.name}</span>
        <span class="sub">{s.tags || s.country}</span>
      </span>
      {#if player.current?.path === s.id && player.playing}<span class="live">LIVE</span>{/if}
    </button>
    <button class="fav" aria-label={streams.isStation(s.id) ? `Hapus ${s.name} dari favorit` : `Favoritkan ${s.name}`} aria-pressed={streams.isStation(s.id)} onclick={() => streams.toggleStation(s)}>
      <svg width="15" height="15" viewBox="0 0 24 24" fill={streams.isStation(s.id) ? '#ff6b81' : 'none'} stroke={streams.isStation(s.id) ? '#ff6b81' : 'currentColor'} stroke-width="2" stroke-linejoin="round" aria-hidden="true"><path d="M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z" /></svg>
    </button>
  </div>
{/snippet}

<style>
  .search {
    width: 100%;
    box-sizing: border-box;
    height: 32px;
    padding: 0 12px;
    border: none;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    color: var(--fg, #fff);
    font: inherit;
    font-size: 12px;
  }
  .search:focus-visible {
    outline: 2px solid var(--tint, #60cdff);
  }
  .label {
    display: block;
    margin: 10px 0 4px 4px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-3, #8b919a);
  }
  .list {
    display: flex;
    flex-direction: column;
    max-height: 240px;
    overflow-y: auto;
    overflow-x: hidden;
  }
  .row {
    display: flex;
    align-items: center;
    border-radius: 12px;
    flex: none;
  }
  .row:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.07);
  }
  .row.active .name {
    color: var(--tint, #60cdff);
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    text-align: left;
  }
  .logo {
    position: relative;
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: 8px;
    overflow: hidden;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    color: var(--fg-2, #aeb3bb);
  }
  .logo img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    background: #fff;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .name {
    font-size: 13px;
    font-weight: 600;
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
  .live {
    padding: 2px 6px;
    border-radius: 6px;
    background: #ff453a;
    color: #fff;
    font-size: 9px;
    font-weight: 800;
  }
  .fav {
    flex: none;
    width: 30px;
    height: 30px;
    border-radius: 15px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-3, #8b919a);
  }
  .muted {
    margin: 4px;
    font-size: 12px;
    color: var(--fg-3, #8b919a);
  }
</style>
