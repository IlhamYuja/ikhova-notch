<script lang="ts">
  import { clockText, POMODORO, timer } from '../modules/timer.svelte';

  /** Waktu sekarang dari App (berdetak saat timer berjalan). */
  let { now }: { now: number } = $props();

  const R = 52;
  const C = 2 * Math.PI * R;
  const shown = $derived(
    timer.kind === 'stopwatch' ? timer.elapsed(now) : timer.kind ? timer.remaining(now) : 0,
  );
  const offset = $derived(C * (1 - (timer.kind ? timer.progress(now) : 0)));
  const title = $derived(
    timer.kind === 'pomodoro'
      ? `Pomodoro · ${timer.phase[0].toUpperCase()}${timer.phase.slice(1)}`
      : timer.kind === 'stopwatch'
        ? 'Stopwatch'
        : timer.kind === 'timer'
          ? 'Timer'
          : 'Timer & fokus',
  );
  const subtitle = $derived(
    timer.kind === 'pomodoro'
      ? `Sesi ${timer.session} dari ${POMODORO.sessions}`
      : timer.kind === 'stopwatch'
        ? timer.laps.length
          ? `Putaran terakhir ${clockText(timer.laps[0])}`
          : 'Tekan Putaran untuk mencatat waktu'
        : timer.kind
          ? `Total ${clockText(timer.duration)}`
          : 'Pilih durasi atau mode di bawah',
  );
  const presets = [5, 10, 25];
</script>

<div class="top">
  <div class="ring" aria-hidden="true">
    <svg width="120" height="120" viewBox="0 0 120 120">
      <circle cx="60" cy="60" r={R} fill="none" stroke="rgba(255,255,255,.15)" stroke-width="9" />
      <circle cx="60" cy="60" r={R} fill="none" stroke="#60cdff" stroke-width="9" stroke-linecap="round" stroke-dasharray={C} stroke-dashoffset={offset} transform="rotate(-90 60 60)" />
    </svg>
    <span class="clock">{clockText(shown)}</span>
  </div>
  <div class="info">
    <span class="h">{title}</span>
    <span class="muted">{subtitle}</span>
    {#if timer.kind}
      <div class="buttons">
        {#if timer.running}
          <button class="primary" onclick={() => timer.pause()}>Jeda</button>
        {:else}
          <button class="primary" onclick={() => timer.resume()}>Lanjut</button>
        {/if}
        {#if timer.kind === 'stopwatch'}
          <button class="secondary" onclick={() => timer.lap(now)} disabled={!timer.running}>Putaran</button>
        {/if}
        <button class="secondary" onclick={() => timer.reset()}>Reset</button>
      </div>
    {/if}
  </div>
</div>
<div class="presets">
  {#each presets as m (m)}
    <button class={['chip', timer.kind === 'timer' && timer.duration === m * 60_000 && 'on']} onclick={() => timer.startTimer(m)}>{m} menit</button>
  {/each}
  <button class={['chip', timer.kind === 'pomodoro' && 'on']} onclick={() => timer.startPomodoro()}>Pomodoro</button>
  <button class={['chip', timer.kind === 'stopwatch' && 'on']} onclick={() => timer.startStopwatch()}>Stopwatch</button>
</div>

<style>
  .top {
    display: flex;
    align-items: center;
    gap: 22px;
  }
  .ring {
    position: relative;
    width: 120px;
    height: 120px;
    flex: none;
  }
  .ring circle:last-child {
    transition: stroke-dashoffset 0.25s linear;
  }
  .clock {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 24px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .info {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .h {
    font-size: 16px;
    font-weight: 600;
  }
  .muted {
    color: var(--fg-2, #aeb3bb);
    font-size: 13px;
  }
  .buttons {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    gap: 8px;
  }
  .primary,
  .secondary {
    height: 38px;
    border-radius: 19px;
    font-size: 13px;
    font-weight: 600;
    text-align: center;
  }
  .primary {
    background: var(--tint, #60cdff);
    color: #000;
  }
  .secondary {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.16);
  }
  .secondary:disabled {
    opacity: 0.5;
  }
  .presets {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 8px;
    margin-top: 14px;
  }
  .chip {
    height: 34px;
    border-radius: 17px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    font-size: 12px;
    font-weight: 600;
    text-align: center;
  }
  .chip:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.18);
  }
  .chip.on {
    background: rgba(96, 205, 255, 0.28);
    color: var(--fg, #fff);
  }
</style>
