<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import { reminders, type Reminder } from '../modules/reminders.svelte';

  interface CalEvent {
    id: string;
    title: string;
    start: number;
    allDay: boolean;
    calendar: string;
  }
  interface CalendarState {
    subscriptions: { url: string; name: string }[];
    events: CalEvent[];
    errors: Record<string, string>;
  }

  let ext = $state<CalendarState | null>(null);
  let linking = $state(false);
  let linkUrl = $state('');
  let linkName = $state('');
  let linkBusy = $state(false);
  let linkError = $state('');

  async function link(e: SubmitEvent) {
    e.preventDefault();
    linkBusy = true;
    linkError = '';
    try {
      ext = await invoke<CalendarState>('calendar_add', { url: linkUrl, name: linkName });
      linkUrl = '';
      linkName = '';
    } catch (err) {
      linkError = String(err);
    } finally {
      linkBusy = false;
    }
  }

  async function unlink(url: string) {
    ext = await invoke<CalendarState>('calendar_remove', { url }).catch(() => ext);
  }

  function externalOn(d: Date, list: CalEvent[] | undefined): CalEvent[] {
    return (list ?? []).filter((e) => sameDay(new Date(e.start), d));
  }

  function clock(ms: number) {
    const d = new Date(ms);
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  }

  onMount(() => {
    const load = async () => (ext = await invoke<CalendarState>('calendar_state').catch(() => null));
    load();
    const id = setInterval(load, 5 * 60_000);
    return () => clearInterval(id);
  });

  const DAY_NAMES = ['Sen', 'Sel', 'Rab', 'Kam', 'Jum', 'Sab', 'Min'];

  const today = new Date();
  let view = $state(new Date(today.getFullYear(), today.getMonth(), 1));
  let selected = $state(new Date(today.getFullYear(), today.getMonth(), today.getDate()));
  let adding = $state(false);
  let title = $state('');
  let time = $state('09:00');

  const sameDay = (a: Date, b: Date) =>
    a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();

  /** Acara yang terjadi pada tanggal `d` (pengingat sekali, harian, atau mingguan). */
  function eventsOn(d: Date, list: Reminder[]): Reminder[] {
    const start = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
    const todayStart = new Date(today.getFullYear(), today.getMonth(), today.getDate()).getTime();
    return list
      .filter((r) => {
        if (r.repeat === 'once') return sameDay(new Date(r.at), d);
        if (r.done || start < todayStart) return false;
        if (r.repeat === 'weekly') return d.getDay() === r.weekday;
        return true; // harian
      })
      .sort((a, b) => a.time.localeCompare(b.time));
  }

  const cells = $derived.by(() => {
    const first = new Date(view.getFullYear(), view.getMonth(), 1);
    // Senin sebagai awal minggu.
    const offset = (first.getDay() + 6) % 7;
    const out: Date[] = [];
    for (let i = 0; i < 42; i++) out.push(new Date(view.getFullYear(), view.getMonth(), 1 - offset + i));
    // Buang baris terakhir bila seluruhnya bulan berikutnya.
    return out[35].getMonth() !== view.getMonth() ? out.slice(0, 35) : out;
  });

  const monthLabel = $derived(view.toLocaleDateString('id-ID', { month: 'long', year: 'numeric' }));
  const selectedLabel = $derived(selected.toLocaleDateString('id-ID', { weekday: 'long', day: 'numeric', month: 'long' }));
  const hijri = $derived.by(() => {
    try {
      return new Intl.DateTimeFormat('id-ID-u-ca-islamic', { day: 'numeric', month: 'long', year: 'numeric' }).format(selected);
    } catch {
      return '';
    }
  });
  const dayEvents = $derived(eventsOn(selected, reminders.list));
  const dayExternal = $derived(externalOn(selected, ext?.events));
  const isPast = $derived(selected.getTime() < new Date(today.getFullYear(), today.getMonth(), today.getDate()).getTime());

  function shift(months: number) {
    view = new Date(view.getFullYear(), view.getMonth() + months, 1);
  }

  function goToday() {
    view = new Date(today.getFullYear(), today.getMonth(), 1);
    selected = new Date(today.getFullYear(), today.getMonth(), today.getDate());
  }

  function pick(d: Date) {
    selected = d;
    if (d.getMonth() !== view.getMonth()) view = new Date(d.getFullYear(), d.getMonth(), 1);
    adding = false;
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!title.trim()) return;
    reminders.add(title, time, 'once', selected);
    title = '';
    adding = false;
  }

  /** Titik penanda: hanya acara sekali/mingguan (harian akan menandai semua tanggal). */
  function marks(d: Date): number {
    return eventsOn(d, reminders.list).filter((r) => r.repeat !== 'daily').length;
  }

  function extMarks(d: Date): number {
    return externalOn(d, ext?.events).length;
  }
</script>

<div class="cal">
  <div class="month">
    <div class="head">
      <span class="title">{monthLabel}</span>
      <span class="nav">
        <button class="today" onclick={goToday}>Hari ini</button>
        <button class="arrow" aria-label="Bulan sebelumnya" onclick={() => shift(-1)}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m15 18-6-6 6-6" /></svg>
        </button>
        <button class="arrow" aria-label="Bulan berikutnya" onclick={() => shift(1)}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 6 6 6-6 6" /></svg>
        </button>
      </span>
    </div>
    <div class="grid" role="grid" aria-label={monthLabel}>
      {#each DAY_NAMES as n, i (n)}<span class={['dow', i >= 5 && 'weekend']}>{n}</span>{/each}
      {#each cells as d (d.getTime())}
        {@render cell(d, marks(d), extMarks(d))}
      {/each}
    </div>
  </div>

  <div class="day">
    <div class="day-head">
      <span class="day-title">{selectedLabel}</span>
      {#if hijri}<span class="hijri">{hijri}</span>{/if}
    </div>
    <div class="events">
      {#each dayExternal as e (e.id)}
        <div class="event ext">
          <span class="time">{e.allDay ? 'Seharian' : clock(e.start)}</span>
          <span class="ev-title">{e.title}</span>
          <span class="rep">{e.calendar}</span>
        </div>
      {/each}
      {#each dayEvents as r (r.id)}
        <div class={['event', r.done && 'done']}>
          <span class="time">{r.time}</span>
          <span class="ev-title">{r.title}</span>
          {#if r.repeat !== 'once'}<span class="rep">{r.repeat === 'daily' ? 'Harian' : 'Mingguan'}</span>{/if}
          <button class="remove" aria-label="Hapus {r.title}" onclick={() => reminders.remove(r.id)}>
            <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
          </button>
        </div>
      {:else}
        {#if !dayExternal.length}<p class="empty">Tidak ada acara.</p>{/if}
      {/each}
    </div>
    {#if adding}
      <form class="add-form" onsubmit={submit}>
        <!-- svelte-ignore a11y_autofocus -->
        <input class="input" placeholder="Nama acara" aria-label="Nama acara" bind:value={title} autofocus />
        <input class="input time-input" type="time" aria-label="Jam acara" bind:value={time} />
        <div class="add-row">
          <button type="button" class="ghost" onclick={() => (adding = false)}>Batal</button>
          <button class="primary" type="submit" disabled={!title.trim()}>Simpan acara</button>
        </div>
        <p class="hint">Island akan mengingatkan saat acara dimulai.</p>
      </form>
    {:else if linking}
      <form class="add-form" onsubmit={link}>
        <!-- svelte-ignore a11y_autofocus -->
        <input class="input" placeholder="Tautan iCal (https://… .ics)" aria-label="Tautan kalender iCal" bind:value={linkUrl} autofocus />
        <input class="input" placeholder="Nama, mis. Kerja" aria-label="Nama kalender" bind:value={linkName} />
        <div class="add-row">
          <button type="button" class="ghost" onclick={() => (linking = false)}>Tutup</button>
          <button class="primary" type="submit" disabled={!linkUrl.trim() || linkBusy}>{linkBusy ? 'Menghubungkan…' : 'Hubungkan'}</button>
        </div>
        {#if linkError}<p class="hint err">{linkError}</p>{/if}
        {#each ext?.subscriptions ?? [] as s (s.url)}
          <div class="sub-row">
            <i class="dot ext static"></i>
            <span class="ev-title">{s.name}</span>
            {#if ext?.errors[s.url]}<span class="rep err" title={ext.errors[s.url]}>gagal</span>{/if}
            <button type="button" class="remove" aria-label="Putuskan {s.name}" onclick={() => unlink(s.url)}>
              <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
            </button>
          </div>
        {/each}
        <p class="hint">Google Kalender: Setelan › kalender › “Alamat rahasia dalam format iCal”. Outlook: Setelan › Kalender bersama › Terbitkan kalender › tautan ICS.</p>
      </form>
    {:else if !isPast}
      <button class="add" onclick={() => (adding = true)}>
        <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
        Tambah acara
      </button>
    {/if}
    {#if !adding && !linking}
      <button class="link-btn" onclick={() => (linking = true)}>
        {ext?.subscriptions.length ? `${ext.subscriptions.length} kalender tersambung` : 'Hubungkan Google/Outlook'}
      </button>
    {/if}
  </div>
</div>

{#snippet cell(d: Date, count: number, external: number)}
  <button
    class={['cell', d.getMonth() !== view.getMonth() && 'other', sameDay(d, today) && 'is-today', sameDay(d, selected) && 'sel']}
    aria-label="{d.toLocaleDateString('id-ID', { day: 'numeric', month: 'long' })}{count ? `, ${count} acara` : ''}"
    aria-pressed={sameDay(d, selected)}
    onclick={() => pick(d)}
  >
    <span>{d.getDate()}</span>
    {#if count || external}
      <span class="dots" aria-hidden="true">
        {#if count}<i class="dot"></i>{/if}
        {#if external}<i class="dot ext"></i>{/if}
      </span>
    {/if}
  </button>
{/snippet}

<style>
  .cal {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr);
    gap: 14px;
  }
  .head,
  .day-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 30px;
    margin-bottom: 6px;
  }
  .title {
    font-size: 15px;
    font-weight: 700;
    text-transform: capitalize;
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .today {
    height: 26px;
    padding: 0 10px;
    border-radius: 13px;
    font-size: 11px;
    font-weight: 600;
    color: var(--tint, #60cdff);
  }
  .today:hover,
  .arrow:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
  }
  .arrow {
    width: 28px;
    height: 28px;
    border-radius: 14px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-1, #d6d9de);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 2px;
  }
  .dow {
    text-align: center;
    font-size: 10px;
    font-weight: 700;
    color: var(--fg-3, #8b919a);
    padding-bottom: 4px;
  }
  .dow.weekend {
    color: #ff8a80;
  }
  .cell {
    position: relative;
    height: 32px;
    border-radius: 10px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-1, #e8eaed);
    font-variant-numeric: tabular-nums;
  }
  .cell:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
  }
  .cell.other {
    color: var(--fg-3, #5c626b);
  }
  .cell.is-today {
    color: var(--tint, #60cdff);
    box-shadow: inset 0 0 0 1.5px rgba(96, 205, 255, 0.6);
  }
  .cell.sel {
    background: var(--tint, #60cdff);
    color: var(--on-tint, #04121c);
    box-shadow: none;
  }
  .dots {
    position: absolute;
    bottom: 3px;
    display: flex;
    gap: 2px;
  }
  .dot {
    width: 4px;
    height: 4px;
    border-radius: 2px;
    background: #ff9f0a;
  }
  .dot.ext {
    background: #4c8dff;
  }
  .dot.static {
    width: 8px;
    height: 8px;
    border-radius: 4px;
    flex: none;
  }
  .event.ext {
    border-left-color: #4c8dff;
  }
  .sub-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }
  .err {
    color: #ff6961;
  }
  .link-btn {
    align-self: center;
    font-size: 11px;
    font-weight: 600;
    color: var(--tint, #60cdff);
  }
  .link-btn:hover {
    text-decoration: underline;
  }
  .cell.sel .dot {
    background: var(--on-tint, #04121c);
  }
  .day {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    padding: 12px;
    border-radius: 18px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.05);
    border: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.07);
  }
  .day-head {
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    margin: 0;
  }
  .day-title {
    font-size: 14px;
    font-weight: 700;
    text-transform: capitalize;
  }
  .hijri {
    font-size: 11px;
    color: var(--fg-3, #8b919a);
  }
  .events {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 150px;
    overflow-y: auto;
  }
  .event {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 8px 7px 10px;
    border-radius: 12px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.07);
    border-left: 3px solid #ff9f0a;
    font-size: 12px;
  }
  .event.done {
    opacity: 0.5;
  }
  .time {
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .ev-title {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rep {
    font-size: 10px;
    color: var(--fg-3, #8b919a);
  }
  .remove {
    width: 22px;
    height: 22px;
    border-radius: 11px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-3, #8a9099);
  }
  .remove:hover {
    color: #ff6961;
    background: rgba(255, 105, 97, 0.12);
  }
  .empty {
    margin: 2px 0;
    font-size: 12px;
    color: var(--fg-3, #8b919a);
  }
  .add {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 34px;
    border-radius: 12px;
    border: 1.5px dashed rgba(var(--fg-rgb, 255, 255, 255), 0.2);
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-1, #d6d9de);
  }
  .add:hover {
    border-color: rgba(96, 205, 255, 0.7);
    color: var(--fg, #fff);
  }
  .add-form {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .add-row {
    display: flex;
    gap: 6px;
  }
  .input {
    all: unset;
    box-sizing: border-box;
    width: 100%;
    height: 36px;
    padding: 0 12px;
    border-radius: 12px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.07);
    border: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    font-size: 13px;
    color: var(--fg, #fff);
    color-scheme: inherit;
  }
  .input:focus {
    border-color: rgba(96, 205, 255, 0.7);
    box-shadow: 0 0 0 3px rgba(96, 205, 255, 0.14);
  }
  .time-input {
    font-size: 15px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .ghost,
  .primary {
    height: 36px;
    padding: 0 12px;
    border-radius: 12px;
    font-size: 12px;
    font-weight: 700;
  }
  .ghost {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    color: var(--fg-1, #d6d9de);
  }
  .primary {
    flex: 1;
    text-align: center;
    background: var(--tint, #60cdff);
    color: var(--on-tint, #04121c);
  }
  .primary:disabled {
    opacity: 0.45;
  }
  .hint {
    margin: 0;
    font-size: 11px;
    color: var(--fg-3, #8b919a);
  }
</style>
