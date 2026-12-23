<script lang="ts">
  import { onMount } from 'svelte';
  import { clockText } from '../modules/timer.svelte';
  import { setText } from '../modules/system';
  import { LANGUAGES, meeting, translate } from '../modules/meeting.svelte';

  let { now, onopennotes }: { now: number; onopennotes: () => void } = $props();

  let view = $state<'meeting' | 'translate'>('meeting');

  // ---- catat meeting
  let source = $state<'both' | 'system' | 'mic'>('both');
  // Bahasa dikunci (default Indonesia): tebakan otomatis per kalimat pendek sering meleset.
  let language = $state(localStorage.getItem('meeting-lang') ?? 'id');
  $effect(() => localStorage.setItem('meeting-lang', language));
  let list = $state<HTMLDivElement | null>(null);

  $effect(() => {
    meeting.lines.length;
    meeting.partial?.text;
    list?.scrollTo({ top: list.scrollHeight, behavior: 'smooth' });
  });

  const progressText = $derived.by(() => {
    const p = meeting.progress;
    if (!p) return 'Menyiapkan…';
    const mb = (n: number) => Math.round(n / 1024 / 1024);
    return `Mengunduh ${p.stage} · ${mb(p.done)}${p.total ? ` / ${mb(p.total)}` : ''} MB`;
  });
  const progressPct = $derived(meeting.progress?.total ? (meeting.progress.done / meeting.progress.total) * 100 : 0);

  // ---- terjemah
  let input = $state('');
  let output = $state('');
  let from = $state('auto');
  let to = $state('id');
  let detected = $state('');
  let busy = $state(false);
  let copied = $state(false);
  let error = $state('');
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function run() {
    if (!input.trim()) {
      output = '';
      return;
    }
    busy = true;
    error = '';
    try {
      const t = await translate(input, to, from);
      output = t.text;
      detected = t.source;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function onInput() {
    clearTimeout(timer);
    timer = setTimeout(run, 600);
  }

  function swap() {
    if (from === 'auto') from = detected || 'en';
    [from, to] = [to, from];
    [input, output] = [output, input];
    run();
  }

  async function copy() {
    await setText(output);
    copied = true;
    setTimeout(() => (copied = false), 1200);
  }

  const langName = (code: string) => LANGUAGES.find(([c]) => c === code)?.[1] ?? code;

  onMount(() => meeting.init());
</script>

<div class="subtabs" role="tablist" aria-label="Suara">
  <button role="tab" aria-selected={view === 'meeting'} class={[view === 'meeting' && 'on']} onclick={() => (view = 'meeting')}>Catat meeting</button>
  <button role="tab" aria-selected={view === 'translate'} class={[view === 'translate' && 'on']} onclick={() => (view = 'translate')}>Terjemah</button>
</div>

{#if view === 'meeting'}
  {#if !meeting.installed}
    <div class="setup">
      <span class="setup-icon" aria-hidden="true">
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" /></svg>
      </span>
      <span class="setup-title">Catatan meeting otomatis</span>
      <span class="setup-sub">Unduh mesin sekali (±200 MB). Suara diproses di laptop, tidak dikirim ke internet.</span>
      {#if meeting.downloading}
        <span class="bar"><span style:width="{progressPct}%"></span></span>
        <span class="setup-sub">{progressText}</span>
      {:else}
        <button class="primary" onclick={() => meeting.install()}>Unduh</button>
      {/if}
      {#if meeting.error}<p class="err">{meeting.error}</p>{/if}
    </div>
  {:else}
    <div class="controls">
      {#if meeting.recording}
        <span class="live"><i></i>Mencatat · {clockText(now - meeting.startedAt)}</span>
        <button class="stop" onclick={() => meeting.stop()}>Selesai</button>
      {:else}
        <span class="seg" role="radiogroup" aria-label="Sumber suara">
          {#each [['both', 'Semua'], ['system', 'Peserta'], ['mic', 'Saya']] as [id, label] (id)}
            <button role="radio" aria-checked={source === id} class={[source === id && 'on']} onclick={() => (source = id as typeof source)}>{label}</button>
          {/each}
        </span>
        <select class="select" bind:value={language} aria-label="Bahasa meeting">
          <option value="id">Indonesia</option>
          <option value="en">Inggris</option>
          <option value="auto">Otomatis</option>
        </select>
        <button class="start" onclick={() => meeting.start(source, language)}>
          <i></i>Mulai
        </button>
      {/if}
    </div>
    <label class="live-tr">
      <span>Terjemahkan langsung ke</span>
      <select class="select small" bind:value={meeting.liveTranslate} aria-label="Terjemahan langsung">
        <option value="">Mati</option>
        {#each LANGUAGES as [code, name] (code)}<option value={code}>{name}</option>{/each}
      </select>
    </label>

    <div class="transcript" bind:this={list}>
      {#each meeting.lines as l, i (i)}
        <p class="line">
          <span class="ts">{clockText(l.at * 1000)}</span>
          <span class="txt">{l.text}{#if l.translated}<span class="tr">{l.translated}</span>{/if}</span>
        </p>
      {:else}
        {#if !meeting.partial}
        <p class="empty">
          {meeting.recording ? 'Mendengarkan…' : 'Mulai saat meeting berlangsung di Zoom, Meet, atau Teams.'}
        </p>
        {/if}
      {/each}
      {#if meeting.partial && meeting.recording}
        <p class="line partial">
          <span class="ts">{clockText(meeting.partial.at * 1000)}</span>
          <span class="txt">{meeting.partial.text}<i class="caret"></i></span>
        </p>
      {/if}
    </div>
    {#if meeting.savedNote && !meeting.recording}
      <button class="saved" onclick={onopennotes}>Tersimpan di Catatan ›</button>
    {/if}
    {#if meeting.error}<p class="err">{meeting.error}</p>{/if}
  {/if}
{:else}
  <div class="tr-head">
    <select class="select" bind:value={from} aria-label="Dari bahasa" onchange={run}>
      <option value="auto">{detected && from === 'auto' ? `Deteksi: ${langName(detected)}` : 'Deteksi otomatis'}</option>
      {#each LANGUAGES as [code, name] (code)}<option value={code}>{name}</option>{/each}
    </select>
    <button class="swap" aria-label="Tukar bahasa" onclick={swap}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 4 3 8l4 4M3 8h14M17 20l4-4-4-4M21 16H7" /></svg>
    </button>
    <select class="select" bind:value={to} aria-label="Ke bahasa" onchange={run}>
      {#each LANGUAGES as [code, name] (code)}<option value={code}>{name}</option>{/each}
    </select>
  </div>
  <div class="tr-boxes">
    <textarea class="box" bind:value={input} oninput={onInput} placeholder="Ketik atau tempel teks" aria-label="Teks asli"></textarea>
    <div class="box out" aria-live="polite">
      {#if busy && !output}<span class="muted">Menerjemahkan…</span>{:else}{output}{/if}
      {#if output}
        <button class="copy" onclick={copy}>{copied ? 'Disalin' : 'Salin'}</button>
      {/if}
    </div>
  </div>
  {#if error}<p class="err">{error}</p>{/if}
{/if}

<style>
  .subtabs {
    display: flex;
    padding: 3px;
    margin-bottom: 12px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
  }
  .subtabs button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    height: 30px;
    border-radius: 11px;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
  }
  .subtabs button.on {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.16);
    color: var(--fg, #fff);
  }
  .setup {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 18px 16px;
    border-radius: 20px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.05);
    text-align: center;
  }
  .setup-icon {
    width: 48px;
    height: 48px;
    margin-bottom: 4px;
    border-radius: 16px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, var(--tint, #60cdff) 18%, transparent);
    color: var(--tint, #60cdff);
  }
  .setup-title {
    font-size: 14px;
    font-weight: 700;
  }
  .setup-sub {
    font-size: 11px;
    color: var(--fg-3, #8b919a);
  }
  .bar {
    width: 220px;
    height: 6px;
    margin-top: 6px;
    border-radius: 3px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
    overflow: hidden;
  }
  .bar > span {
    display: block;
    height: 100%;
    background: var(--tint, #60cdff);
    transition: width 0.3s;
  }
  .primary {
    margin-top: 8px;
    height: 34px;
    padding: 0 22px;
    border-radius: 17px;
    background: var(--tint, #60cdff);
    color: var(--on-tint, #04121c);
    font-size: 13px;
    font-weight: 700;
    display: flex;
    align-items: center;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .seg {
    display: flex;
    padding: 3px;
    border-radius: 12px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.07);
  }
  .seg button {
    height: 28px;
    padding: 0 10px;
    border-radius: 9px;
    display: flex;
    align-items: center;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
  }
  .seg button.on {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.18);
    color: var(--fg, #fff);
  }
  .select {
    height: 34px;
    padding: 0 10px;
    border: none;
    border-radius: 12px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.07);
    color: var(--fg, #fff);
    font: inherit;
    font-size: 12px;
    min-width: 0;
  }
  .select option {
    background: #1e2128;
    color: #fff;
  }
  .select.small {
    height: 28px;
  }
  .start,
  .stop {
    margin-left: auto;
    height: 34px;
    padding: 0 16px 0 12px;
    border-radius: 17px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 700;
  }
  .start {
    background: #ff453a;
    color: #fff;
  }
  .start i {
    width: 10px;
    height: 10px;
    border-radius: 5px;
    background: #fff;
  }
  .stop {
    padding: 0 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
  }
  .live {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .live i {
    width: 10px;
    height: 10px;
    border-radius: 5px;
    background: #ff453a;
    animation: pulse 1.2s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
  .live-tr {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 10px;
    font-size: 11px;
    color: var(--fg-3, #8b919a);
  }
  .transcript {
    margin-top: 10px;
    max-height: 240px;
    overflow-y: auto;
    padding: 10px 12px;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.05);
  }
  .partial .txt {
    color: var(--fg-2, #c9ced6);
  }
  .caret {
    display: inline-block;
    width: 6px;
    height: 6px;
    margin-left: 6px;
    border-radius: 50%;
    background: var(--tint, #60cdff);
    vertical-align: middle;
    animation: pulse 1s ease-in-out infinite;
  }
  .line {
    display: flex;
    gap: 10px;
    margin: 0 0 8px;
    font-size: 13px;
    line-height: 1.45;
  }
  .ts {
    flex: none;
    padding-top: 2px;
    font-size: 10px;
    color: var(--fg-3, #8b919a);
    font-variant-numeric: tabular-nums;
  }
  .txt {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .tr {
    font-size: 12px;
    color: var(--tint, #60cdff);
  }
  .empty {
    margin: 0;
    font-size: 12px;
    color: var(--fg-3, #8b919a);
  }
  .saved {
    margin-top: 8px;
    font-size: 12px;
    font-weight: 700;
    color: var(--tint, #60cdff);
  }
  .err {
    margin: 8px 0 0;
    font-size: 11px;
    color: #ff6961;
  }
  .tr-head {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 34px minmax(0, 1fr);
    gap: 8px;
    align-items: center;
  }
  .swap {
    width: 34px;
    height: 34px;
    border-radius: 17px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
  }
  .tr-boxes {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 8px;
  }
  .box {
    position: relative;
    box-sizing: border-box;
    height: 170px;
    padding: 12px 14px;
    border: none;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
    color: var(--fg, #fff);
    font: inherit;
    font-size: 14px;
    line-height: 1.5;
    resize: none;
    overflow-y: auto;
    white-space: pre-wrap;
  }
  textarea.box:focus {
    outline: none;
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--tint, #60cdff) 60%, transparent);
  }
  .box.out {
    background: color-mix(in srgb, var(--tint, #60cdff) 10%, transparent);
  }
  .muted {
    color: var(--fg-3, #8b919a);
  }
  .copy {
    position: absolute;
    right: 8px;
    bottom: 8px;
    height: 26px;
    padding: 0 12px;
    border-radius: 13px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
    font-size: 11px;
    font-weight: 700;
    display: flex;
    align-items: center;
  }
</style>
