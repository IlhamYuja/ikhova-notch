<script lang="ts">
  import { onMount } from 'svelte';
  import AppIcon from '../components/AppIcon.svelte';
  import { duration, screenTime, type ScreenTimeReport } from '../modules/wellbeing';

  let report = $state<ScreenTimeReport | null>(null);

  const top = $derived(report?.apps.slice(0, 6) ?? []);
  const maxApp = $derived(Math.max(1, ...top.map((a) => a.secs)));
  const maxDay = $derived(Math.max(1, ...(report?.week.map((d) => d.secs) ?? [1])));
  const COLORS = ['#60cdff', '#30d158', '#ffd166', '#ff9f0a', '#bf5af2', '#ff6b81'];

  function dayLabel(date: string) {
    const [y, m, d] = date.split('-').map(Number);
    return new Date(y, m - 1, d).toLocaleDateString('id-ID', { weekday: 'short' });
  }

  onMount(() => {
    const tick = async () => (report = await screenTime());
    tick();
    const id = setInterval(tick, 15_000);
    return () => clearInterval(id);
  });
</script>

{#if report}
  <div class="st">
    <div class="summary">
      <span class="label">Hari ini</span>
      <span class="total">{duration(report.todaySecs)}</span>
      <div class="week" aria-label="7 hari terakhir">
        {#each report.week as d (d.date)}
          <span class="bar-col" title="{d.date}: {duration(d.secs)}">
            <span class="bar" style:height="{Math.max(4, (d.secs / maxDay) * 52)}px"></span>
            <span class="dlabel">{dayLabel(d.date)}</span>
          </span>
        {/each}
      </div>
    </div>
    <div class="apps">
      {#each top as a, i (a.exe)}
        <div class="app">
          <AppIcon path={a.path} name={a.name} size={20} />
          <span class="name">{a.name}</span>
          <span class="meter"><span style:width="{(a.secs / maxApp) * 100}%" style:background={COLORS[i % COLORS.length]}></span></span>
          <span class="dur">{duration(a.secs)}</span>
        </div>
      {:else}
        <p class="empty">Belum ada data hari ini. Waktu dihitung saat kamu memakai aplikasi.</p>
      {/each}
    </div>
  </div>
  <p class="note">Dihitung dari jendela yang aktif; tidak dihitung saat komputer diam lebih dari 2 menit. Data hanya disimpan di komputer ini.</p>
{:else}
  <p class="empty">Memuat screen time…</p>
{/if}

<style>
  .st {
    display: grid;
    grid-template-columns: 170px minmax(0, 1fr);
    gap: 12px;
  }
  .summary {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 12px 14px;
    border-radius: 18px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
  }
  .label {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-3, #8b919a);
  }
  .total {
    font-size: 24px;
    font-weight: 700;
  }
  .week {
    display: flex;
    align-items: flex-end;
    gap: 6px;
    height: 72px;
    margin-top: 6px;
  }
  .bar-col {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }
  .bar {
    width: 100%;
    max-width: 14px;
    border-radius: 4px;
    background: var(--tint, #60cdff);
  }
  .bar-col:last-child .bar {
    background: #fff;
  }
  .dlabel {
    font-size: 9px;
    color: var(--fg-3, #8b919a);
  }
  .apps {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .app {
    display: grid;
    grid-template-columns: 20px minmax(0, 1fr) 90px 52px;
    align-items: center;
    gap: 10px;
    min-height: 34px;
    font-size: 12px;
  }
  .name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 600;
  }
  .meter {
    height: 6px;
    border-radius: 3px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    overflow: hidden;
  }
  .meter > span {
    display: block;
    height: 100%;
    border-radius: 3px;
  }
  .dur {
    text-align: right;
    color: var(--fg-2, #aeb3bb);
    font-variant-numeric: tabular-nums;
  }
  .empty,
  .note {
    margin: 6px 0 0;
    font-size: 11px;
    color: var(--fg-3, #8b919a);
  }
</style>
