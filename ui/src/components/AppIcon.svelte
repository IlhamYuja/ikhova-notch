<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';

  /** Ikon aplikasi dari file .exe-nya (sama dengan ikon di taskbar). */
  let { path, name, size = 20 }: { path: string | null | undefined; name: string; size?: number } = $props();

  let src = $state<string | null>(null);

  $effect(() => {
    src = null;
    if (!path) return;
    let cancelled = false;
    invoke<string | null>('file_icon', { path, size: size * 2 })
      .then((icon) => !cancelled && (src = icon))
      .catch(() => {});
    return () => (cancelled = true);
  });
</script>

{#if src}
  <img {src} alt="" width={size} height={size} />
{:else}
  <span class="fallback" style:width="{size}px" style:height="{size}px" style:font-size="{size * 0.5}px" aria-hidden="true">{name.slice(0, 1).toUpperCase()}</span>
{/if}

<style>
  img {
    flex: none;
    display: block;
    object-fit: contain;
  }
  .fallback {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 6px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
    font-weight: 700;
    color: var(--fg-1, #d6d9de);
  }
</style>
