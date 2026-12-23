<script lang="ts">
  let { src, size, radius, accent }: { src: string | null; size: number; radius: number; accent: string } = $props();
</script>

{#if src}
  <img {src} alt="" width={size} height={size} style:border-radius="{radius}px" />
{:else}
  <span style:width="{size}px" style:height="{size}px" style:border-radius="{radius}px" style:background={accent} aria-hidden="true">
    <svg width={size / 2} height={size / 2} viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2.5" stroke-linecap="round"><path d="M9 18V5l12-2v13" /><circle cx="6" cy="18" r="3" /><circle cx="18" cy="16" r="3" /></svg>
  </span>
{/if}

<style>
  img {
    flex: none;
    display: block;
    object-fit: cover;
  }
  span {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
  }
</style>
