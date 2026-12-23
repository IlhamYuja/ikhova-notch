<script lang="ts">
  import { onMount } from 'svelte';
  import { reminders, repeatLabel, type Repeat } from '../modules/reminders.svelte';
  import { eyeSettings, prayerToday, setEyeSettings, setPrayerEnabled, setPrayerOffset, type EyeSettings, type PrayerDay } from '../modules/wellbeing';

  let prayer = $state<PrayerDay | null>(null);
  let tuning = $state(false);

  async function nudge(key: string, delta: number) {
    if (!prayer) return;
    const next = (prayer.offsets[key] ?? 0) + delta;
    const updated = await setPrayerOffset(key, next);
    if (updated) prayer = updated;
  }
  let eyes = $state<EyeSettings | null>(null);
  let nowMin = $state(minutesNow());

  function minutesNow() {
    const d = new Date();
    return d.getHours() * 60 + d.getMinutes();
  }

  /** Waktu sholat berikutnya (Terbit bukan waktu sholat). */
  const nextPrayer = $derived(prayer?.times.find((t) => t.key !== 'terbit' && t.key !== 'imsak' && t.minutes > nowMin) ?? null);

  function untilText(min: number) {
    const diff = min - nowMin;
    const h = Math.floor(diff / 60);
    return h > 0 ? `${h} j ${diff % 60} m lagi` : `${diff} m lagi`;
  }

  async function togglePrayer() {
    if (!prayer) return;
    prayer.enabled = !prayer.enabled;
    await setPrayerEnabled(prayer.enabled);
  }

  async function updateEyes(change: Partial<EyeSettings>) {
    if (!eyes) return;
    eyes = await setEyeSettings({ ...eyes, ...change }).catch(() => eyes);
  }

  onMount(() => {
    prayerToday().then((p) => (prayer = p));
    eyeSettings().then((e) => (eyes = e));
    const id = setInterval(() => (nowMin = minutesNow()), 30_000);
    return () => clearInterval(id);
  });

  let adding = $state(false);
  let title = $state('');
  let time = $state(defaultTime());
  let repeat = $state<Repeat>('once');
  let date = $state(today());

  const open = $derived(reminders.list.filter((r) => !r.done));
  const finished = $derived(reminders.list.filter((r) => r.done).length);

  function today(): string {
    const d = new Date();
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  }

  function defaultTime(): string {
    const d = new Date(Date.now() + 60 * 60_000);
    return `${String(d.getHours()).padStart(2, '0')}:00`;
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!title.trim() || !time) return;
    const [y, m, d] = date.split('-').map(Number);
    reminders.add(title, time, repeat, repeat === 'once' ? new Date(y, m - 1, d) : undefined);
    title = '';
    adding = false;
  }

  const weekday = $derived.by(() => {
    const [y, m, d] = date.split('-').map(Number);
    return y ? new Date(y, m - 1, d).toLocaleDateString('id-ID', { weekday: 'long' }) : '';
  });

  function setFrom(d: Date) {
    time = `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
    date = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  }

  function quick(minutes: number) {
    setFrom(new Date(Date.now() + minutes * 60_000));
    if (repeat === 'daily') repeat = 'once';
  }

  function tomorrowMorning() {
    const d = new Date();
    d.setDate(d.getDate() + 1);
    d.setHours(8, 0, 0, 0);
    setFrom(d);
    if (repeat === 'daily') repeat = 'once';
  }

  function clearFinished() {
    reminders.list.filter((r) => r.done).forEach((r) => reminders.remove(r.id));
  }
</script>

{#if adding}
  <form class="form" onsubmit={submit}>
    <div class="head">
      <span class="h">Pengingat baru</span>
    </div>

    <label class="field">
      <span class="label">Judul</span>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="input" placeholder="Mis. Rapat tim, minum obat…" bind:value={title} autofocus />
    </label>

    <div class="when">
      <label class="field time-field">
        <span class="label">Jam</span>
        <input class="input time" type="time" bind:value={time} />
      </label>
      <div class="quick" role="group" aria-label="Pilihan cepat">
        <button type="button" class="qchip" onclick={() => quick(15)}>+15 mnt</button>
        <button type="button" class="qchip" onclick={() => quick(60)}>+1 jam</button>
        <button type="button" class="qchip" onclick={tomorrowMorning}>Besok 08.00</button>
      </div>
    </div>

    <div class="field">
      <span class="label" id="repeat-label">Ulangi</span>
      <div class="seg" role="radiogroup" aria-labelledby="repeat-label">
        {#each [['once', 'Sekali'], ['daily', 'Setiap hari'], ['weekly', 'Setiap minggu']] as [value, label] (value)}
          <button type="button" role="radio" aria-checked={repeat === value} class={[repeat === value && 'on']} onclick={() => (repeat = value as Repeat)}>{label}</button>
        {/each}
      </div>
    </div>

    {#if repeat !== 'daily'}
      <label class="field">
        <span class="label">{repeat === 'weekly' ? `Mulai (setiap ${weekday})` : 'Tanggal'}</span>
        <input class="input" type="date" bind:value={date} />
      </label>
    {/if}

    <div class="buttons">
      <button type="button" class="ghost" onclick={() => (adding = false)}>Batal</button>
      <button class="primary" type="submit" disabled={!title.trim()}>Simpan pengingat</button>
    </div>
  </form>
{:else}
  <div class="head">
    <span class="h">Pengingat</span>
    <span class="tools">
      {#if finished > 0}<button class="link" onclick={clearFinished}>Hapus yang selesai</button>{/if}
      <button class="pill" onclick={() => (adding = true)}>+ Pengingat</button>
    </span>
  </div>
  {#if prayer}
    <section class="prayer">
      <div class="prayer-head">
        <span class="p-title">
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9" /></svg>
          Jadwal sholat · {prayer.city}
        </span>
        <span class="p-actions">
          <button class={['tune', tuning && 'on']} aria-pressed={tuning} title="Koreksi menit agar sama dengan jadwal masjid" onclick={() => (tuning = !tuning)}>{tuning ? 'Selesai' : 'Koreksi'}</button>
          <button class={['switch', prayer.enabled && 'on']} role="switch" aria-checked={prayer.enabled} aria-label="Pengingat waktu sholat" title="Pengingat saat waktu sholat tiba" onclick={togglePrayer}><span></span></button>
        </span>
      </div>
      <div class="times">
        {#each prayer.times as t (t.key)}
          <span class={['ptime', nextPrayer?.key === t.key && 'next', t.minutes <= nowMin && 'past']}>
            <span class="pname">{t.name}</span>
            <span class="pclock">{t.time}</span>
            {#if tuning}
              <span class="nudge">
                <button aria-label="{t.name} satu menit lebih awal" onclick={() => nudge(t.key, -1)}>−</button>
                <button aria-label="{t.name} satu menit lebih lambat" onclick={() => nudge(t.key, 1)}>+</button>
              </span>
              <span class="off">{(prayer.offsets[t.key] ?? 0) > 0 ? '+' : ''}{prayer.offsets[t.key] ?? 0}m</span>
            {/if}
          </span>
        {/each}
      </div>
      {#if nextPrayer}<p class="next-line">{nextPrayer.name} {nextPrayer.time} · {untilText(nextPrayer.minutes)}</p>{/if}
    </section>
  {:else}
    <p class="muted hint">Atur kota di tab Cuaca untuk menampilkan jadwal sholat.</p>
  {/if}

  {#if eyes}
    <div class="eyes">
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="#60cdff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z" /><circle cx="12" cy="12" r="3" /></svg>
      <span class="eyes-text">Istirahat mata tiap</span>
      <span class="seg small" role="radiogroup" aria-label="Interval istirahat mata">
        {#each [20, 30, 45, 60] as m (m)}
          <button role="radio" aria-checked={eyes.minutes === m} class={[eyes.minutes === m && 'on']} disabled={!eyes.enabled} onclick={() => updateEyes({ minutes: m })}>{m}m</button>
        {/each}
      </span>
      <button class={['switch', eyes.enabled && 'on']} role="switch" aria-checked={eyes.enabled} aria-label="Pengingat istirahat mata" onclick={() => updateEyes({ enabled: !eyes?.enabled })}><span></span></button>
    </div>
  {/if}

  <div class="list">
    {#each open as r (r.id)}
      <div class="item">
        <span class="time">{r.time}</span>
        <span class="info">
          <span class="strong ellipsis">{r.title}</span>
          <span class="muted">{repeatLabel(r)}</span>
        </span>
        <button class="remove" aria-label="Hapus {r.title}" onclick={() => reminders.remove(r.id)}>×</button>
      </div>
    {:else}
      <p class="muted empty">Belum ada pengingat. Island akan memanjang saat waktunya tiba.</p>
    {/each}
  </div>
{/if}

<style>
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 30px;
    margin-bottom: 8px;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .h {
    font-size: 14px;
    font-weight: 600;
  }
  .strong {
    font-weight: 600;
    font-size: 13px;
  }
  .muted {
    color: var(--fg-2, #aeb3bb);
    font-size: 12px;
  }
  .ellipsis {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .empty {
    margin: 0;
    line-height: 1.5;
  }
  .link {
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
  }
  .link:hover {
    color: var(--fg, #fff);
  }
  .pill {
    height: 30px;
    padding: 0 12px;
    border-radius: 15px;
    background: var(--tint, #60cdff);
    color: #000;
    font-size: 12px;
    font-weight: 600;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 230px;
    overflow-y: auto;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 10px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
  }
  .time {
    width: 56px;
    text-align: center;
    padding: 6px 0;
    border-radius: 10px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    font-size: 14px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .remove {
    width: 26px;
    height: 26px;
    border-radius: 13px;
    text-align: center;
    color: var(--fg-3, #8a9099);
  }
  .remove:hover {
    color: #ff6961;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
  }
  .hint {
    margin: 0 0 10px;
  }
  .prayer {
    margin-bottom: 10px;
    padding: 12px 14px;
    border-radius: 18px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.05);
    border: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.08);
  }
  .prayer-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 10px;
  }
  .p-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-weight: 700;
  }
  .p-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .tune {
    height: 24px;
    padding: 0 10px;
    border-radius: 12px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    font-size: 11px;
    font-weight: 700;
    color: var(--fg-1, #d6d9de);
  }
  .tune.on {
    background: var(--tint, #a8c7fa);
    color: var(--on-tint, #0b1220);
  }
  .nudge {
    display: flex;
    gap: 2px;
    margin-top: 2px;
  }
  .nudge button {
    width: 20px;
    height: 20px;
    border-radius: 6px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 13px;
    font-weight: 700;
    color: var(--fg, #fff);
  }
  .nudge button:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.22);
  }
  .off {
    font-size: 9px;
    color: var(--fg-2, #b8f5c7);
    font-variant-numeric: tabular-nums;
  }
  .times {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 4px;
  }
  .ptime {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 6px 0;
    border-radius: 10px;
  }
  .ptime.next {
    background: var(--tint, #a8c7fa);
    color: var(--on-tint, #0b1220);
  }
  .ptime.past {
    opacity: 0.45;
  }
  .pname {
    font-size: 10px;
    font-weight: 600;
  }
  .pclock {
    font-size: 13px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .next-line {
    margin: 8px 0 0;
    font-size: 11px;
    color: var(--fg-2, #b8f5c7);
  }
  .eyes {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 12px;
    padding: 8px 12px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.05);
    font-size: 12px;
  }
  .eyes-text {
    font-weight: 600;
  }
  .seg.small {
    margin-left: auto;
    padding: 3px;
    border-radius: 12px;
  }
  .seg.small button {
    height: 24px;
    padding: 0 8px;
    font-size: 11px;
  }
  .seg button:disabled {
    opacity: 0.4;
  }
  .switch {
    flex: none;
    position: relative;
    width: 34px;
    height: 20px;
    border-radius: 10px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.2);
    transition: background 0.2s;
  }
  .switch > span {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    transition: transform 0.25s cubic-bezier(0.3, 1.4, 0.5, 1);
  }
  .switch.on {
    background: var(--tint, #a8c7fa);
  }
  .switch.on > span {
    transform: translateX(14px);
  }
  .form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .form .head {
    margin-bottom: 0;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .label {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-3, #8b919a);
  }
  .input {
    all: unset;
    box-sizing: border-box;
    width: 100%;
    height: 44px;
    padding: 0 14px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
    border: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    font-size: 14px;
    color: var(--fg, #fff);
    color-scheme: inherit;
    transition: border-color 0.2s, box-shadow 0.2s, background 0.2s;
  }
  .input::placeholder {
    color: var(--fg-3, #7d838c);
  }
  .input:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
  }
  .input:focus {
    border-color: rgba(96, 205, 255, 0.7);
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    box-shadow: 0 0 0 4px rgba(96, 205, 255, 0.14);
  }
  .when {
    display: flex;
    align-items: flex-end;
    gap: 10px;
  }
  .time-field {
    flex: none;
    width: 132px;
  }
  .input.time {
    font-size: 20px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.02em;
  }
  .quick {
    flex: 1;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding-bottom: 6px;
  }
  .qchip {
    height: 32px;
    padding: 0 12px;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-1, #d6d9de);
  }
  .qchip:hover {
    background: rgba(96, 205, 255, 0.18);
    color: var(--fg, #fff);
  }
  .seg {
    display: flex;
    padding: 4px;
    border-radius: 14px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
    border: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.1);
  }
  .seg button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    text-align: center;
    height: 36px;
    border-radius: 10px;
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
    transition: background 0.2s, color 0.2s;
  }
  .seg button.on {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.16);
    color: var(--fg, #fff);
  }
  .seg button:focus-visible,
  .qchip:focus-visible,
  .ghost:focus-visible,
  .primary:focus-visible {
    outline: 2px solid var(--tint, #60cdff);
    outline-offset: 2px;
  }
  .buttons {
    display: flex;
    gap: 8px;
    margin-top: 2px;
  }
  .ghost {
    height: 42px;
    padding: 0 18px;
    border-radius: 21px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-1, #d6d9de);
  }
  .ghost:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.14);
  }
  .primary {
    flex: 1;
    height: 42px;
    border-radius: 21px;
    background: var(--tint, #60cdff);
    color: #000;
    font-size: 13px;
    font-weight: 700;
    text-align: center;
  }
  .primary:hover:not(:disabled) {
    filter: brightness(1.08);
  }
  .primary:disabled {
    opacity: 0.45;
    cursor: default;
  }
</style>
