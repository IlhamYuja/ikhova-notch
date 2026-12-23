<script lang="ts">
  import { onMount } from 'svelte';
  import { formatMs } from '../../modules/media';
  import { player } from '../../modules/player.svelte';
  import { episodeTrack, podcastEpisodes, searchPodcasts, streams, type Episode, type Podcast } from '../../modules/streams.svelte';

  let query = $state('');
  let results = $state<Podcast[]>([]);
  let open = $state<Podcast | null>(null);
  let episodes = $state<Episode[]>([]);
  let loading = $state(false);
  let error = $state('');
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function run() {
    loading = true;
    error = '';
    try {
      results = await searchPodcasts(query);
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  function onInput() {
    clearTimeout(timer);
    timer = setTimeout(run, 400);
  }

  async function show(p: Podcast) {
    open = p;
    episodes = [];
    loading = true;
    error = '';
    try {
      episodes = await podcastEpisodes(p.feed);
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  function play(i: number) {
    if (!open) return;
    const p = open;
    player.playList(episodes.map((e) => episodeTrack(e, p)), i);
  }

  onMount(() => {
    streams.init();
    run();
  });
</script>

{#if open}
  <div class="pod-head">
    <button class="back" onclick={() => (open = null)}>‹ Podcast</button>
    <button class={['follow', streams.isPodcast(open.id) && 'on']} onclick={() => open && streams.togglePodcast(open)}>
      {streams.isPodcast(open.id) ? 'Diikuti' : '+ Ikuti'}
    </button>
  </div>
  <div class="pod-info">
    {#if open.artwork}<img class="art big" src={open.artwork} alt="" />{/if}
    <span class="text">
      <span class="name">{open.name}</span>
      <span class="sub">{open.author}</span>
    </span>
  </div>
  <div class="list">
    {#if loading}<p class="muted">Memuat episode…</p>{/if}
    {#if error}<p class="muted">Gagal memuat: {error}</p>{/if}
    {#each episodes as e, i (e.url)}
      <button class={['row', player.current?.path === e.url && 'active']} onclick={() => play(i)}>
        <span class="text">
          <span class="name">{e.title}</span>
          <span class="sub">{e.published}{e.durationMs ? ` · ${formatMs(e.durationMs)}` : ''}</span>
        </span>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4v16l13-8z" /></svg>
      </button>
    {/each}
  </div>
{:else}
  <input class="search" type="search" placeholder="Cari podcast…" aria-label="Cari podcast" bind:value={query} oninput={onInput} />
  {#if streams.podcasts.length && !query}
    <span class="label">Diikuti</span>
    <div class="grid">
      {#each streams.podcasts as p (p.id)}{@render tile(p)}{/each}
    </div>
  {/if}
  <span class="label">{query ? 'Hasil pencarian' : 'Podcast Indonesia'}</span>
  {#if loading && !results.length}<p class="muted">Memuat…</p>{/if}
  {#if error}<p class="muted">Gagal memuat: {error}</p>{/if}
  <div class="grid">
    {#each results as p (p.id)}{@render tile(p)}{/each}
  </div>
{/if}

{#snippet tile(p: Podcast)}
  <button class="tile" onclick={() => show(p)} title={p.name}>
    {#if p.artwork}<img class="art" src={p.artwork} alt="" />{:else}<span class="art"></span>{/if}
    <span class="tile-name">{p.name}</span>
    <span class="sub">{p.author}</span>
  </button>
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
    margin: 10px 0 6px 4px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-3, #8b919a);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px;
    max-height: 250px;
    overflow-y: auto;
    overflow-x: hidden;
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    text-align: left;
  }
  .tile:hover .art {
    filter: brightness(1.1);
    transform: scale(1.02);
  }
  .art {
    width: 100%;
    aspect-ratio: 1;
    border-radius: 12px;
    object-fit: cover;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    transition: transform 0.15s;
  }
  .art.big {
    width: 64px;
    flex: none;
  }
  .tile-name {
    font-size: 11px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pod-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .back {
    font-size: 12px;
    font-weight: 700;
    color: var(--tint, #60cdff);
  }
  .follow {
    height: 26px;
    padding: 0 12px;
    border-radius: 13px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    font-size: 11px;
    font-weight: 700;
  }
  .follow.on {
    background: var(--tint, #60cdff);
    color: var(--on-tint, #04121c);
  }
  .pod-info {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 10px 0;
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
    gap: 10px;
    padding: 8px 10px;
    border-radius: 12px;
    text-align: left;
    flex: none;
    color: var(--fg-2, #aeb3bb);
  }
  .row:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.07);
  }
  .row.active .name {
    color: var(--tint, #60cdff);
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
  .muted {
    margin: 4px;
    font-size: 12px;
    color: var(--fg-3, #8b919a);
  }
</style>
