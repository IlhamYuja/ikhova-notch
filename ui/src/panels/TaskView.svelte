<script lang="ts">
  import { onMount } from 'svelte';
  import AppIcon from '../components/AppIcon.svelte';
  import { bytes, taskEnd, taskList, type TaskInfo } from '../modules/wellbeing';

  let tasks = $state<TaskInfo[]>([]);
  let sort = $state<'memory' | 'cpu'>('memory');
  let confirming = $state<string | null>(null);
  let message = $state('');

  const sorted = $derived([...tasks].sort((a, b) => (sort === 'cpu' ? b.cpu - a.cpu : b.memory - a.memory)).slice(0, 40));

  async function end(t: TaskInfo) {
    if (confirming !== t.exe) {
      confirming = t.exe;
      return;
    }
    confirming = null;
    try {
      const n = await taskEnd(t.exe);
      message = `${t.name} diakhiri (${n} proses)`;
      tasks = await taskList();
    } catch (e) {
      message = String(e);
    }
  }

  onMount(() => {
    const tick = async () => (tasks = await taskList());
    tick();
    // Pembacaan kedua memberi angka CPU (butuh dua sampel).
    const id = setInterval(tick, 2000);
    return () => clearInterval(id);
  });
</script>

<div class="head">
  <span class="seg" role="group" aria-label="Urutkan">
    <button class={[sort === 'memory' && 'on']} aria-pressed={sort === 'memory'} onclick={() => (sort = 'memory')}>Memori</button>
    <button class={[sort === 'cpu' && 'on']} aria-pressed={sort === 'cpu'} onclick={() => (sort = 'cpu')}>CPU</button>
  </span>
  <span class="count">{tasks.length} aplikasi</span>
</div>
<div class="list">
  {#each sorted as t (t.exe)}
    <div class="row">
      <span class="who">
        <AppIcon path={t.path} name={t.name} size={22} />
        <span class="name">
          <span class="ellipsis">{t.name}</span>
          {#if t.count > 1}<span class="sub">{t.count} proses</span>{/if}
        </span>
      </span>
      <span class="cpu">{t.cpu.toFixed(1).replace('.', ',')}%</span>
      <span class="mem">{bytes(t.memory)}</span>
      {#if t.protected}
        <span class="lock" title="Proses sistem, tidak bisa diakhiri">
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" aria-hidden="true"><path d="M5 11h14v10H5zM8 11V7a4 4 0 0 1 8 0v4" /></svg>
        </span>
      {:else}
        <button class={['end', confirming === t.exe && 'confirm']} onclick={() => end(t)} onblur={() => confirming === t.exe && (confirming = null)}>
          {confirming === t.exe ? 'Yakin?' : 'Akhiri'}
        </button>
      {/if}
    </div>
  {/each}
</div>
{#if message}<p class="msg">{message}</p>{/if}

<style>
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
  }
  .seg {
    display: inline-flex;
    padding: 3px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
  }
  .seg button {
    display: flex;
    align-items: center;
    height: 24px;
    padding: 0 12px;
    border-radius: 11px;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
  }
  .seg button.on {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.2);
    color: var(--fg, #fff);
  }
  .count {
    font-size: 11px;
    color: var(--fg-3, #8b919a);
  }
  .list {
    display: flex;
    flex-direction: column;
    max-height: 280px;
    overflow-y: auto;
    overflow-x: hidden;
    padding: 4px 10px;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.05);
  }
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 54px 64px 62px;
    align-items: center;
    gap: 8px;
    min-height: 38px;
    font-size: 12px;
  }
  .row + .row {
    border-top: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.05);
  }
  .who {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .name {
    display: flex;
    flex-direction: column;
    min-width: 0;
    font-weight: 600;
  }
  .ellipsis {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub {
    font-size: 10px;
    font-weight: 400;
    color: var(--fg-3, #8b919a);
  }
  .cpu,
  .mem {
    text-align: right;
    color: var(--fg-1, #d6d9de);
    font-variant-numeric: tabular-nums;
  }
  .end {
    height: 26px;
    border-radius: 13px;
    text-align: center;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    font-size: 11px;
    font-weight: 700;
    color: #ff8a80;
  }
  .end:hover {
    background: rgba(255, 105, 97, 0.18);
  }
  .end.confirm {
    background: #ff453a;
    color: var(--fg, #fff);
  }
  .lock {
    display: flex;
    justify-content: center;
    color: var(--fg-3, #5c626b);
  }
  .msg {
    margin: 6px 0 0;
    font-size: 11px;
    color: var(--fg-2, #aeb3bb);
  }
</style>
