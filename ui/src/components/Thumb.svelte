<script lang="ts">
  import { thumbnail } from '../modules/player.svelte';

  /** Thumbnail file dari Windows (gambar, video, cover lagu); `label` bila tidak ada. */
  let { path, preview = null, label, size = 160 }: { path: string | null; preview?: string | null; label: string; size?: number } = $props();

  let loaded = $state<string | null>(null);
  const src = $derived(preview ?? loaded);

  $effect(() => {
    loaded = null;
    if (preview || !path) return;
    let cancelled = false;
    thumbnail(path, size).then((t) => {
      if (!cancelled) loaded = t;
    });
    return () => (cancelled = true);
  });
</script>

{#if src}
  <img {src} alt="" />
{:else}
  <span class="placeholder">{label}</span>
{/if}
{#if label === 'MP4' && src}
  <span class="play" aria-hidden="true">
    <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5v14l11-7z" /></svg>
  </span>
{/if}

<style>
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .placeholder {
    font-size: 11px;
    font-weight: 700;
    color: var(--fg-2, #aeb3bb);
  }
  .play {
    position: absolute;
    inset: 0;
    margin: auto;
    width: 26px;
    height: 26px;
    border-radius: 13px;
    background: rgba(0, 0, 0, 0.55);
    display: flex;
    align-items: center;
    justify-content: center;
  }
</style>
