<script lang="ts">
  import { onMount } from 'svelte';
  import Cover from '../components/Cover.svelte';
  import { formatMs, type MediaAction, type MediaState } from '../modules/media';
  import { player, type Track } from '../modules/player.svelte';
  import type { LyricLine } from '../modules/status';
  import RadioView from './media/RadioView.svelte';
  import PodcastView from './media/PodcastView.svelte';

  let {
    media,
    positionMs,
    accent,
    lyric = '',
    lyricLines = [],
    local,
    repeat = 'off',
    oncontrol,
    onseek = () => {},
    onrepeat = () => {},
  }: {
    media: MediaState;
    positionMs: number;
    accent: string;
    /** Baris lirik yang sedang dinyanyikan (LRCLIB), kosong bila tidak ada. */
    lyric?: string;
    /** Lirik bertimestamp (LRCLIB) untuk tampilan lirik bergerak. */
    lyricLines?: LyricLine[];
    /** `media` berasal dari pemutar lokal Ikhova Notch (bukan Spotify/YouTube/dll.). */
    local: boolean;
    /** Mode ulang aplikasi lain (atau ulang buatan Ikhova Notch). */
    repeat?: 'off' | 'one' | 'all';
    oncontrol: (action: MediaAction) => void;
    /** Geser posisi di aplikasi lain (ms). */
    onseek?: (ms: number) => void;
    onrepeat?: () => void;
  } = $props();

  /** Posisi bisa digeser: pemutar lokal, atau aplikasi yang mengizinkan (YouTube, Spotify). */
  const seekable = $derived(local ? !player.current?.live && media.durationMs > 0 : !!media.canSeek);
  const loopMode = $derived(local ? player.loop : repeat);

  function seekTo(ms: number) {
    if (local) player.seek(ms);
    else onseek(ms);
  }

  function cycleLoop() {
    if (local) player.cycleLoop();
    else onrepeat();
  }

  type View = 'semua' | 'favorit' | 'folder';
  /** Sumber pustaka: musik di laptop, radio online, atau podcast. */
  let source = $state<'musik' | 'radio' | 'podcast'>('musik');
  let view = $state<View>('semua');
  let openFolder = $state<string | null>(null);
  let query = $state('');
  let limit = $state(60);
  /** Posisi slider saat sedang digeser (null = ikuti lagu). */
  let scrub = $state<number | null>(null);
  /** Lirik: mati, di samping pemutar (potongan baris), atau lengkap (menggantikan pustaka). */
  let lyricMode = $state<'off' | 'side' | 'full'>('off');
  let lyricBox = $state<HTMLDivElement | null>(null);

  /** Indeks baris lirik yang sedang dinyanyikan. */
  const activeLine = $derived.by(() => {
    let idx = -1;
    for (let i = 0; i < lyricLines.length; i++) {
      if (lyricLines[i].at > positionMs) break;
      idx = i;
    }
    return idx;
  });

  // Gulir otomatis: baris aktif selalu di sepertiga atas kotak lirik.
  $effect(() => {
    const i = activeLine;
    const box = lyricBox;
    if (!box || i < 0) return;
    const el = box.querySelector<HTMLElement>(`[data-line="${i}"]`);
    if (el) box.scrollTo({ top: el.offsetTop - box.clientHeight / 3, behavior: 'smooth' });
  });

  $effect(() => {
    if (!lyricLines.length) lyricMode = 'off';
  });

  const hasMedia = $derived(media.hasSession && media.title !== '');
  const progress = $derived(media.durationMs > 0 ? (positionMs / media.durationMs) * 100 : 0);
  const shownPos = $derived(scrub ?? positionMs);

  const tracks = $derived.by(() => {
    const all = player.library?.tracks ?? [];
    let list: Track[];
    if (view === 'favorit') {
      const fav = new Set(player.favorites);
      list = all.filter((t) => fav.has(t.path));
    } else if (view === 'folder') {
      list = openFolder ? all.filter((t) => t.folder === openFolder) : [];
    } else list = all;
    const q = query.trim().toLowerCase();
    return q ? list.filter((t) => `${t.title} ${t.artist} ${t.album}`.toLowerCase().includes(q)) : list;
  });
  const favCount = $derived(player.favorites.length);

  function setView(v: View) {
    view = v;
    openFolder = null;
    limit = 60;
  }

  function commitSeek(e: Event) {
    seekTo(Number((e.currentTarget as HTMLInputElement).value));
    scrub = null;
  }

  onMount(() => {
    player.init();
    player.loadLibrary();
  });
</script>

{#snippet heart(on: boolean, size = 16)}
  <svg width={size} height={size} viewBox="0 0 24 24" fill={on ? '#ff6b81' : 'none'} stroke={on ? '#ff6b81' : 'currentColor'} stroke-width="2" stroke-linejoin="round" aria-hidden="true"><path d="M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z" /></svg>
{/snippet}

{#snippet playPause(playing: boolean, size: number)}
  {#if playing}
    <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M6 4h4v16H6zM14 4h4v16h-4z" /></svg>
  {:else}
    <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4v16l13-8z" /></svg>
  {/if}
{/snippet}

{#if hasMedia}
  <div class={['player-wrap', lyricMode === 'side' && 'split']}>
  <div class="player">
  <div class="now">
    <Cover src={media.cover} size={local ? 84 : 72} radius={18} {accent} />
    <div class="info">
      <div class="title-row">
        <span class="title">{media.title}</span>
        {#if local && player.current}
          <button class="icon-btn" aria-label={player.isFavorite(player.current.path) ? 'Hapus dari favorit' : 'Tambah ke favorit'} aria-pressed={player.isFavorite(player.current.path)} onclick={() => player.current && player.toggleFavorite(player.current.path)}>
            {@render heart(player.isFavorite(player.current.path), 18)}
          </button>
        {/if}
      </div>
      <span class="muted ellipsis">{media.artist || (local ? 'Artis tidak diketahui' : '')}{!local && media.app ? `${media.artist ? ' · ' : ''}${media.app}` : ''}</span>
      {#if lyric && lyricMode === 'off'}
        {#key lyric}<span class="lyric ellipsis">♪ {lyric}</span>{/key}
      {/if}
      {#if seekable}
        <input
          class="seek"
          type="range"
          min="0"
          max={Math.max(1, media.durationMs)}
          step="1000"
          value={shownPos}
          style:--p={(media.durationMs ? (shownPos / media.durationMs) * 100 : 0) / 100}
          aria-label="Posisi lagu"
          oninput={(e) => (scrub = Number(e.currentTarget.value))}
          onchange={commitSeek}
        />
      {:else}
        <span class="progress" aria-hidden="true"><span style:width="{progress}%"></span></span>
      {/if}
      {#if media.durationMs > 0}
        <span class="times"><span>{formatMs(shownPos)}</span><span>{formatMs(media.durationMs)}</span></span>
      {/if}
    </div>
  </div>
  <div class="controls">
    {#if local && lyricMode !== 'side'}
      <button class={['small', player.shuffle && 'on']} aria-label="Acak" aria-pressed={player.shuffle} title="Acak" onclick={() => player.toggleShuffle()}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5" /></svg>
      </button>
    {/if}
    {#if seekable && lyricMode !== 'side'}
      <button class="small" aria-label="Mundur 10 detik" title="Mundur 10 detik" onclick={() => seekTo(positionMs - 10_000)}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 12a9 9 0 1 0 3-6.7L3 8" /><path d="M3 3v5h5" /><text x="12" y="15.5" font-size="7.5" font-weight="700" text-anchor="middle" fill="currentColor" stroke="none">10</text></svg>
      </button>
    {/if}
    <button aria-label="Lagu sebelumnya" onclick={() => oncontrol('previous')}>
      <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M6 5h2v14H6zM20 5v14L9 12z" /></svg>
    </button>
    <button class="main" aria-label={media.playing ? 'Jeda' : 'Putar'} onclick={() => oncontrol('toggle')}>
      {@render playPause(media.playing, 28)}
    </button>
    <button aria-label="Lagu berikutnya" onclick={() => oncontrol('next')}>
      <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M16 5h2v14h-2zM4 5v14l11-7z" /></svg>
    </button>
    {#if lyricLines.length}
      <button
        class={['small', 'lyric-btn', lyricMode !== 'off' && 'on']}
        aria-label="Lirik"
        aria-pressed={lyricMode !== 'off'}
        title="Lirik"
        onclick={() => (lyricMode = lyricMode === 'off' ? 'side' : 'off')}
      >
        <!-- mikrofon vokal dengan nada: ikon lirik -->
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m11 7.6-7.4 9.2a2 2 0 0 0 .1 2.6l.4.4a2 2 0 0 0 2.6.1L16 12.4" /><circle cx="16" cy="7" r="5" /><path d="M5 21l1-1" /></svg>
      </button>
    {/if}
    {#if seekable && lyricMode !== 'side'}
      <button class="small" aria-label="Maju 10 detik" title="Maju 10 detik" onclick={() => seekTo(positionMs + 10_000)}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-3-6.7L21 8" /><path d="M21 3v5h-5" /><text x="12" y="15.5" font-size="7.5" font-weight="700" text-anchor="middle" fill="currentColor" stroke="none">10</text></svg>
      </button>
      <button
        class={['small', loopMode !== 'off' && 'on']}
        aria-label={loopMode === 'one' ? 'Ulang satu lagu' : loopMode === 'all' ? 'Ulang semua' : 'Tanpa pengulangan'}
        title={loopMode === 'one' ? 'Ulang satu lagu' : loopMode === 'all' ? 'Ulang semua' : 'Tanpa pengulangan'}
        onclick={cycleLoop}
      >
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m17 2 4 4-4 4" /><path d="M3 11v-1a4 4 0 0 1 4-4h14M7 22l-4-4 4-4" /><path d="M21 13v1a4 4 0 0 1-4 4H3" />{#if loopMode === 'one'}<text x="12" y="14.5" font-size="7" font-weight="700" text-anchor="middle" fill="currentColor" stroke="none">1</text>{/if}</svg>
      </button>
    {/if}
  </div>
  </div>
  {#if lyricMode === 'side' && lyricLines.length}
    <div class="snippet" aria-live="polite" aria-label="Lirik yang sedang dinyanyikan">
      {#key activeLine}
        <div class="snip-lines">
          {#each [activeLine - 1, activeLine, activeLine + 1, activeLine + 2] as i, n (n)}
            {#if i >= 0 && i < lyricLines.length}
              <span class={['snip', i === activeLine && 'now', i < activeLine && 'prev']}>{lyricLines[i].text || '♪'}</span>
            {:else}
              <span class="snip empty-line">&nbsp;</span>
            {/if}
          {/each}
        </div>
      {/key}
      <button class="full-btn" onclick={() => (lyricMode = 'full')}>
        Lihat lirik lengkap
        <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6" /></svg>
      </button>
    </div>
  {/if}
  </div>
  {#if local && player.error}<p class="muted note">{player.error}</p>{/if}
{/if}

{#if lyricMode === 'full' && lyricLines.length}
  <section class="lyrics-view" aria-label="Lirik">
    <div class="lyrics-head">
      <span>Lirik</span>
      <button class="full-btn" onclick={() => (lyricMode = 'side')}>
        Ringkas
        <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 15 6-6 6 6" /></svg>
      </button>
    </div>
    <div class="lyrics" bind:this={lyricBox} style:--accent={accent}>
      {#each lyricLines as line, i (i)}
        <button
          class={['line', i === activeLine && 'active', i < activeLine && 'past']}
          data-line={i}
          disabled={!seekable}
          title={seekable ? 'Putar dari baris ini' : ''}
          onclick={() => seekable && seekTo(line.at)}
        >{line.text || '♪'}</button>
      {/each}
    </div>
    <p class="credit">Lirik dari LRCLIB</p>
  </section>
{:else}
<section class="library" aria-label="Pustaka">
  <div class="sources" role="tablist" aria-label="Sumber">
    {#each [['musik', 'Musik'], ['radio', 'Radio'], ['podcast', 'Podcast']] as [id, label] (id)}
      <button role="tab" aria-selected={source === id} class={[source === id && 'on']} onclick={() => (source = id as typeof source)}>{label}</button>
    {/each}
  </div>
  {#if source === 'radio'}
    <RadioView />
  {:else if source === 'podcast'}
    <PodcastView />
  {:else}
  <div class="lib-head">
    <span class="seg" role="tablist" aria-label="Tampilan pustaka">
      <button role="tab" aria-selected={view === 'semua'} class={[view === 'semua' && 'on']} onclick={() => setView('semua')}>Semua{player.library ? ` · ${player.library.tracks.length}` : ''}</button>
      <button role="tab" aria-selected={view === 'favorit'} class={[view === 'favorit' && 'on']} onclick={() => setView('favorit')}>Favorit{favCount ? ` · ${favCount}` : ''}</button>
      <button role="tab" aria-selected={view === 'folder'} class={[view === 'folder' && 'on']} onclick={() => setView('folder')}>Folder</button>
    </span>
    <input class="search" type="search" placeholder="Cari lagu…" aria-label="Cari lagu" bind:value={query} />
  </div>

  {#if player.loading && !player.library}
    <p class="muted note">Memindai musik di laptop…</p>
  {:else if view === 'folder' && !openFolder}
    <div class="list">
      {#each player.library?.folders ?? [] as f (f.path)}
        <div class="row folder">
          <button class="row-main" onclick={() => ((openFolder = f.path), (limit = 60))} title={f.path}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#ffd166" stroke-width="2" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>
            <span class="ellipsis grow">{f.name}</span>
            <span class="muted num">{f.count} lagu</span>
          </button>
          <button class="icon-btn" aria-label="Hapus folder {f.name} dari pustaka" title="Hapus dari pustaka (file tidak dihapus)" onclick={() => player.removeFolder(f.path)}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
          </button>
        </div>
      {/each}
      <button class="row add" onclick={() => player.addFolder()}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
        Tambah folder musik
      </button>
    </div>
  {:else}
    <div class="actions">
      {#if view === 'folder' && openFolder}
        <button class="chip" onclick={() => (openFolder = null)}>‹ {player.library?.folders.find((f) => f.path === openFolder)?.name ?? 'Folder'}</button>
      {/if}
      <button class="chip play" disabled={!tracks.length} onclick={() => player.playList(tracks, player.shuffle ? undefined : 0)}>
        <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4v16l13-8z" /></svg>Putar semua
      </button>
      <button class="chip" disabled={!tracks.length} onclick={() => (player.shuffle || player.toggleShuffle(), player.playList(tracks))}>
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5" /></svg>Acak
      </button>
      {#if view === 'semua'}
        <button class="chip ghost" title="Pindai ulang folder musik" disabled={player.loading} onclick={() => player.loadLibrary(true)}>{player.loading ? 'Memindai…' : 'Pindai ulang'}</button>
      {/if}
    </div>
    <div class="list">
      {#each tracks.slice(0, limit) as t, i (t.path)}
        {@render trackRow(t, i)}
      {:else}
        <p class="muted note">
          {#if query}Tidak ada lagu yang cocok.
          {:else if view === 'favorit'}Belum ada favorit. Ketuk ♡ di samping lagu untuk menambahkannya.
          {:else}Belum ada musik. Tambahkan folder lewat tab Folder.{/if}
        </p>
      {/each}
      {#if tracks.length > limit}
        <button class="row add" onclick={() => (limit += 100)}>Tampilkan lebih banyak ({tracks.length - limit} lagi)</button>
      {/if}
    </div>
  {/if}
  {/if}
</section>
{/if}

{#snippet trackRow(t: Track, i: number)}
  <div class={['row', player.current?.path === t.path && 'active']}>
    <button class="row-main" onclick={() => player.playList(tracks, i)} title={t.path}>
      <span class="badge" aria-hidden="true">
        {#if player.current?.path === t.path && player.playing}
          <span class="eq"><i></i><i></i><i></i></span>
        {:else}
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M9 18V5l12-2v13" /><circle cx="6" cy="18" r="3" /><circle cx="18" cy="16" r="3" /></svg>
        {/if}
      </span>
      <span class="track grow">
        <span class="ellipsis t-title">{t.title}</span>
        {#if t.artist}<span class="ellipsis muted t-artist">{t.artist}</span>{/if}
      </span>
      {#if t.durationMs}<span class="muted num">{formatMs(t.durationMs)}</span>{/if}
    </button>
    <button class="icon-btn" aria-label={player.isFavorite(t.path) ? `Hapus ${t.title} dari favorit` : `Favoritkan ${t.title}`} aria-pressed={player.isFavorite(t.path)} onclick={() => player.toggleFavorite(t.path)}>
      {@render heart(player.isFavorite(t.path), 15)}
    </button>
  </div>
{/snippet}

<style>
  .now {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 13px;
  }
  .title-row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .title {
    flex: 1;
    min-width: 0;
    font-size: 16px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .muted {
    color: var(--fg-2, #b8bcc4);
  }
  .ellipsis {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .note {
    margin: 4px 0 0;
    font-size: 12px;
  }
  .lyric {
    margin-top: 2px;
    font-size: 12px;
    color: var(--fg-1, #e8eaed);
    animation: lyric-in 0.35s ease;
  }
  @keyframes lyric-in {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
  .progress {
    margin-top: 8px;
    height: 4px;
    border-radius: 2px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.2);
    overflow: hidden;
  }
  .progress > span {
    display: block;
    height: 100%;
    background: #fff;
    transition: width 0.5s linear;
  }
  .seek {
    --t: 6px;
    -webkit-appearance: none;
    appearance: none;
    width: 100%;
    height: 16px;
    margin: 6px 0 0;
    background: transparent;
    cursor: pointer;
  }
  .seek::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(to right, #fff calc(var(--t) + (100% - 2 * var(--t)) * var(--p, 0)), rgba(var(--fg-rgb, 255, 255, 255), 0.2) calc(var(--t) + (100% - 2 * var(--t)) * var(--p, 0)));
  }
  .seek::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 12px;
    height: 12px;
    margin-top: -4px;
    border-radius: 50%;
    background: #fff;
    transition: transform 0.15s;
  }
  .seek:hover::-webkit-slider-thumb {
    transform: scale(1.25);
  }
  .seek:focus-visible {
    outline: 2px solid var(--tint, #60cdff);
    border-radius: 4px;
  }
  .times {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    color: var(--fg-2, #aeb3bb);
    font-variant-numeric: tabular-nums;
  }
  .controls {
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 14px;
    margin-top: 6px;
  }
  .controls button {
    width: 42px;
    height: 42px;
    border-radius: 21px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg, #fff);
  }
  .controls button.main {
    width: 50px;
    height: 50px;
    border-radius: 25px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
  }
  .controls button.small {
    width: 34px;
    height: 34px;
    color: var(--fg-2, #9ba1aa);
  }
  .controls button.small.on {
    color: var(--tint, #60cdff);
  }
  .controls button:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
  }
  .player-wrap.split {
    display: grid;
    grid-template-columns: 236px minmax(0, 1fr);
    gap: 16px;
    align-items: stretch;
  }
  .split .now {
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
  }
  .split .info {
    width: 100%;
  }
  .split .controls {
    justify-content: flex-start;
    gap: 6px;
  }
  .snippet {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 10px;
    min-width: 0;
    padding: 14px 16px;
    border-radius: 18px;
    background: color-mix(in srgb, var(--accent, #60cdff) 14%, rgba(var(--fg-rgb, 255, 255, 255), 0.04));
  }
  .snip-lines {
    display: flex;
    flex-direction: column;
    gap: 8px;
    animation: snip-up 0.45s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes snip-up {
    from {
      transform: translateY(14px);
      opacity: 0.4;
    }
  }
  .snip {
    font-size: 13px;
    font-weight: 600;
    line-height: 1.35;
    color: rgba(var(--fg-rgb, 255, 255, 255), 0.38);
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .snip.prev {
    color: rgba(var(--fg-rgb, 255, 255, 255), 0.28);
    font-size: 13px;
  }
  .snip.now {
    /* Baris yang sedang dinyanyikan selalu utuh, tidak dipotong. */
    display: block;
    overflow: visible;
    -webkit-line-clamp: unset;
    line-clamp: unset;
    font-size: 17px;
    font-weight: 800;
    color: var(--fg, #fff);
  }
  .full-btn {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 12px;
    border-radius: 13px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    font-size: 11px;
    font-weight: 700;
    color: var(--fg, #fff);
  }
  .full-btn:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.18);
  }
  .lyrics-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: 4px 0 4px;
    font-size: 13px;
    font-weight: 700;
  }
  .lyrics-view {
    margin-top: 10px;
    padding-top: 6px;
    border-top: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.1);
  }
  .lyrics {
    position: relative;
    max-height: 300px;
    overflow-y: auto;
    padding: 8px 4px 120px;
    scrollbar-width: none;
    mask-image: linear-gradient(to bottom, transparent 0, #000 12%, #000 80%, transparent 100%);
  }
  .line {
    display: block;
    width: 100%;
    padding: 6px 4px;
    border-radius: 10px;
    text-align: left;
    font-size: 18px;
    font-weight: 700;
    line-height: 1.3;
    color: rgba(var(--fg-rgb, 255, 255, 255), 0.35);
    transition: color 0.35s ease, transform 0.35s ease;
    transform-origin: left center;
  }
  .line.past {
    color: rgba(var(--fg-rgb, 255, 255, 255), 0.55);
  }
  .line.active {
    color: var(--fg, #fff);
    transform: scale(1.04);
  }
  .line:not(:disabled):hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
    color: rgba(var(--fg-rgb, 255, 255, 255), 0.85);
  }
  .line:disabled {
    cursor: default;
  }
  .credit {
    margin: 6px 0 0;
    font-size: 10px;
    color: var(--fg-3, #6b7178);
  }
  .icon-btn {
    flex: none;
    width: 30px;
    height: 30px;
    border-radius: 15px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-2, #9ba1aa);
  }
  .icon-btn:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    color: var(--fg, #fff);
  }

  .library {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }
  .player-wrap + .library,
  .note + .library {
    margin-top: 10px;
    padding-top: 12px;
    border-top: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.1);
  }
  .sources {
    display: flex;
    gap: 18px;
    padding: 0 4px 2px;
  }
  .sources button {
    position: relative;
    padding: 2px 0 6px;
    font-size: 14px;
    font-weight: 700;
    color: var(--fg-3, #8b919a);
  }
  .sources button.on {
    color: var(--fg, #fff);
  }
  .sources button.on::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    border-radius: 1px;
    background: var(--tint, #60cdff);
  }
  .lib-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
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
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
    white-space: nowrap;
  }
  .seg button.on {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.2);
    color: var(--fg, #fff);
  }
  .search {
    flex: 1;
    min-width: 140px;
    height: 30px;
    padding: 0 12px;
    border: none;
    border-radius: 15px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    color: var(--fg, #fff);
    font: inherit;
    font-size: 12px;
  }
  .search::placeholder {
    color: var(--fg-3, #8b919a);
  }
  .search:focus-visible {
    outline: 2px solid var(--tint, #60cdff);
  }
  .actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 12px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    font-size: 12px;
    font-weight: 600;
    color: var(--fg, #fff);
  }
  .chip.play {
    background: #fff;
    color: #111;
  }
  .chip.ghost {
    margin-left: auto;
    background: transparent;
    color: var(--fg-2, #9ba1aa);
  }
  .chip:hover:not(:disabled) {
    filter: brightness(1.15);
  }
  .chip:disabled {
    opacity: 0.5;
  }
  .list {
    display: flex;
    flex-direction: column;
    max-height: 300px;
    overflow-x: hidden;
    overflow-y: auto;
    padding-right: 4px;
    scrollbar-width: thin;
    scrollbar-color: rgba(var(--fg-rgb, 255, 255, 255), 0.25) transparent;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    border-radius: 12px;
    flex: none;
  }
  .row:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.07);
  }
  .row.active .t-title {
    color: var(--tint, #60cdff);
  }
  .row-main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 8px;
    text-align: left;
    color: var(--fg, #fff);
    font-size: 13px;
  }
  .row.add {
    gap: 8px;
    padding: 9px 10px;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
  }
  .badge {
    flex: none;
    width: 30px;
    height: 30px;
    border-radius: 8px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-2, #9ba1aa);
  }
  .track {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .t-artist {
    font-size: 11px;
  }
  .num {
    flex: none;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
  .eq {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    height: 12px;
  }
  .eq i {
    width: 3px;
    border-radius: 1px;
    background: var(--tint, #60cdff);
    animation: eq 0.9s ease-in-out infinite;
  }
  .eq i:nth-child(2) {
    animation-delay: -0.3s;
  }
  .eq i:nth-child(3) {
    animation-delay: -0.6s;
  }
  @keyframes eq {
    0%,
    100% {
      height: 3px;
    }
    50% {
      height: 12px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .snip-lines,
    .lyric,
    .eq i {
      animation: none;
    }
    .eq i {
      height: 8px;
    }
  }
</style>
