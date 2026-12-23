<script lang="ts">
  import type { IconKind } from '../modules/weather';

  let { kind, size = 16, accent = '#ffd166' }: { kind: IconKind; size?: number; accent?: string } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if kind === 'sun'}
    <g stroke={accent}><circle cx="12" cy="12" r="4.5" /><path d="M12 1.5v2M12 20.5v2M1.5 12h2M20.5 12h2M4.6 4.6 6 6M18 18l1.4 1.4M4.6 19.4 6 18M18 6l1.4-1.4" /></g>
  {:else if kind === 'moon'}
    <path stroke="#e8eaed" d="M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5z" />
  {:else if kind === 'partly' || kind === 'partlyNight'}
    {#if kind === 'partly'}
      <g stroke={accent}><circle cx="8" cy="8" r="3" /><path d="M8 2v1M2 8h1M3.8 3.8l.7.7M12.2 3.8l-.7.7" /></g>
    {:else}
      <path stroke="#e8eaed" d="M12 7.5A4.5 4.5 0 0 1 6.5 2a4.5 4.5 0 1 0 5.5 5.5z" />
    {/if}
    <path stroke="#ffffff" d="M9 20h9a3.5 3.5 0 0 0 0-7 5 5 0 0 0-9.6 1.2A2.9 2.9 0 0 0 9 20z" />
  {:else if kind === 'cloud'}
    <path stroke="#ffffff" d="M7 19h10a4.5 4.5 0 0 0 0-9 6.5 6.5 0 0 0-12.5 1.8A3.7 3.7 0 0 0 7 19z" />
  {:else if kind === 'fog'}
    <path stroke="#ffffff" d="M4 9h16M2 13h20M5 17h14" />
  {:else}
    <path stroke="#ffffff" d="M7 15h10a4 4 0 0 0 0-8 6 6 0 0 0-11.5 1.6A3.3 3.3 0 0 0 7 15z" />
    {#if kind === 'drizzle'}
      <path stroke="#60cdff" d="M9 18.5v1M13 18.5v1M17 18.5v1" />
    {:else if kind === 'rain'}
      <path stroke="#60cdff" d="M8 18l-1 3M12 18l-1 3M16 18l-1 3" />
    {:else if kind === 'snow'}
      <path stroke="#e8eaed" d="M8 19h.01M12 21h.01M16 19h.01" stroke-width="3" />
    {:else}
      <path stroke={accent} d="m13 16-3 4h4l-2 3" />
    {/if}
  {/if}
</svg>
