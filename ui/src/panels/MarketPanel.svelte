<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';

  interface Quote {
    code: string;
    name: string;
    price: number;
    currency: string;
    change: number;
    idr: number | null;
    spark: number[];
  }
  interface Watchlist {
    currencies: string[];
    crypto: string[];
    stocks: string[];
  }
  interface MarketState {
    currencies: Quote[];
    crypto: Quote[];
    stocks: Quote[];
    watch: Watchlist;
    updated: number;
  }
  type Kind = keyof Watchlist;

  let data = $state<MarketState | null>(null);
  let loading = $state(false);
  let error = $state('');
  let editing = $state<Kind | null>(null);
  let newCode = $state('');

  const SECTIONS: { kind: Kind; title: string; hint: string }[] = [
    { kind: 'currencies', title: 'Kurs ke Rupiah', hint: 'Kode mata uang, mis. AUD' },
    { kind: 'crypto', title: 'Kripto', hint: 'Kode koin, mis. DOGE' },
    { kind: 'stocks', title: 'Saham & indeks', hint: 'Kode saham, mis. ASII atau AAPL' },
  ];

  async function load(force = false) {
    loading = true;
    error = '';
    try {
      data = await invoke<MarketState>('market_get', { force });
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  async function setWatch(kind: Kind, codes: string[]) {
    loading = true;
    try {
      data = await invoke<MarketState>('market_set_watch', { kind, codes });
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  function add(kind: Kind, e: SubmitEvent) {
    e.preventDefault();
    if (!data || !newCode.trim()) return;
    setWatch(kind, [...data.watch[kind], newCode.trim()]);
    newCode = '';
  }

  /** Hapus satu kode dari daftar pantauan (kode tampil bisa tanpa ".JK" atau "^"). */
  function drop(kind: Kind, code: string) {
    if (!data) return;
    const c = code.toUpperCase();
    setWatch(
      kind,
      data.watch[kind].filter((w) => {
        const u = w.toUpperCase();
        return u !== c && u !== `${c}.JK` && u !== `^${c}`;
      }),
    );
  }

  const fmt = (n: number, digits = 2) =>
    n.toLocaleString('id-ID', { minimumFractionDigits: n >= 1000 ? 0 : digits, maximumFractionDigits: n >= 1000 ? 0 : digits });

  function priceText(q: Quote, kind: Kind) {
    if (kind === 'currencies') return `Rp${fmt(q.price)}`;
    if (kind === 'crypto') return q.idr ? `Rp${fmt(q.idr, 0)}` : `$${fmt(q.price)}`;
    return q.currency === 'IDR' ? fmt(q.price) : `${fmt(q.price)} ${q.currency}`;
  }

  function sparkPath(values: number[]) {
    if (values.length < 2) return '';
    const min = Math.min(...values);
    const max = Math.max(...values);
    const span = max - min || 1;
    return values
      .map((v, i) => `${i ? 'L' : 'M'}${((i / (values.length - 1)) * 60).toFixed(1)},${(18 - ((v - min) / span) * 16).toFixed(1)}`)
      .join(' ');
  }

  onMount(() => {
    load();
    const id = setInterval(() => load(), 5 * 60_000);
    return () => clearInterval(id);
  });
</script>

<div class="top">
  <span class="updated">
    {#if data}Diperbarui {new Date(data.updated).toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit' })}{/if}
  </span>
  <button class="refresh" disabled={loading} onclick={() => load(true)}>{loading ? 'Memuat…' : 'Segarkan'}</button>
</div>

{#if data}
  <div class="sections">
    {#each SECTIONS as sec (sec.kind)}
      <section class="sec">
        <div class="sec-head">
          <span class="sec-title">{sec.title}</span>
          <button class="edit" onclick={() => ((editing = editing === sec.kind ? null : sec.kind), (newCode = ''))}>{editing === sec.kind ? 'Selesai' : 'Ubah'}</button>
        </div>
        {#each data[sec.kind] as q (q.code)}
          <div class="row">
            <span class="who">
              <span class="code">{q.code}</span>
              <span class="name">{q.name}</span>
            </span>
            <svg class="spark" width="60" height="20" viewBox="0 0 60 20" aria-hidden="true">
              <path d={sparkPath(q.spark)} fill="none" stroke={q.change >= 0 ? '#30d158' : '#ff6961'} stroke-width="1.6" stroke-linejoin="round" />
            </svg>
            <span class="price">
              <span>{priceText(q, sec.kind)}</span>
              <span class={['chg', q.change >= 0 ? 'up' : 'down']}>{q.change >= 0 ? '▲' : '▼'} {Math.abs(q.change).toFixed(2).replace('.', ',')}%</span>
            </span>
            {#if editing === sec.kind}
              <button class="drop" aria-label="Hapus {q.code}" onclick={() => drop(sec.kind, q.code)}>×</button>
            {/if}
          </div>
        {:else}
          <p class="empty">Belum ada data.</p>
        {/each}
        {#if editing === sec.kind}
          <form class="add" onsubmit={(e) => add(sec.kind, e)}>
            <!-- svelte-ignore a11y_autofocus -->
            <input class="input" placeholder={sec.hint} aria-label={sec.hint} bind:value={newCode} autofocus />
            <button class="add-btn" type="submit" disabled={!newCode.trim()}>Tambah</button>
          </form>
        {/if}
      </section>
    {/each}
  </div>
  <p class="note">Data Yahoo Finance, bisa tertunda ±15 menit. Bukan saran investasi.</p>
{:else if error}
  <p class="empty">Gagal memuat: {error}</p>
{:else}
  <p class="empty">Memuat data pasar…</p>
{/if}

<style>
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 10px;
  }
  .updated {
    font-size: 11px;
    color: var(--fg-3, #8b919a);
  }
  .refresh,
  .edit {
    height: 26px;
    padding: 0 12px;
    border-radius: 13px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    font-size: 11px;
    font-weight: 700;
    color: var(--fg-1, #d6d9de);
  }
  .edit {
    height: 22px;
    padding: 0 10px;
    background: transparent;
    color: var(--tint, #60cdff);
  }
  .sections {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .sec {
    padding: 8px 14px 10px;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.05);
    border: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.07);
  }
  .sec-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 2px;
  }
  .sec-title {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-3, #8b919a);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 40px;
  }
  .row + .row {
    border-top: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.05);
  }
  .who {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .code {
    font-size: 13px;
    font-weight: 700;
  }
  .name {
    font-size: 10px;
    color: var(--fg-3, #8b919a);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .spark {
    flex: none;
  }
  .price {
    width: 130px;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    font-size: 13px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .chg {
    font-size: 10px;
    font-weight: 700;
  }
  .chg.up {
    color: #30d158;
  }
  .chg.down {
    color: #ff6961;
  }
  .drop {
    width: 22px;
    height: 22px;
    border-radius: 11px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: #ff6961;
    font-size: 16px;
  }
  .add {
    display: flex;
    gap: 6px;
    margin-top: 6px;
  }
  .input {
    all: unset;
    flex: 1;
    box-sizing: border-box;
    height: 32px;
    padding: 0 12px;
    border-radius: 10px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    font-size: 12px;
    color: var(--fg, #fff);
    text-transform: uppercase;
  }
  .add-btn {
    height: 32px;
    padding: 0 12px;
    border-radius: 10px;
    background: var(--tint, #60cdff);
    color: var(--on-tint, #04121c);
    font-size: 12px;
    font-weight: 700;
  }
  .add-btn:disabled {
    opacity: 0.45;
  }
  .empty,
  .note {
    margin: 6px 0 0;
    font-size: 11px;
    color: var(--fg-3, #8b919a);
  }
</style>
