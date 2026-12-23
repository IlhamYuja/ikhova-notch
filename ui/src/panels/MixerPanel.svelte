<script lang="ts">
  import { onMount } from 'svelte';
  import {
    getMixer,
    setMicMute,
    setMicVolume,
    setMute,
    setOutput,
    setSession,
    setVolume,
    throttle,
    type MixerState,
    type OutputDevice,
  } from '../modules/audio';
  import { listDisplays, setBrightness, type Display } from '../modules/system';
  import { batteryForOutput, bluetoothDevices, type BluetoothInfo } from '../modules/status';

  /** Volume master terbaru dari event, agar slider ikut bergerak saat tombol keyboard ditekan. */
  let { master }: { master: { level: number; muted: boolean } } = $props();

  let mixer = $state<MixerState | null>(null);
  /** Daftar perangkat yang sedang dibuka. */
  let open = $state<'output' | 'input' | null>(null);
  let outputError = $state('');

  async function chooseOutput(id: string) {
    outputError = '';
    try {
      await setOutput(id);
      open = null;
      dragging = false;
      await refresh();
    } catch {
      outputError = 'Gagal mengganti perangkat.';
    }
  }
  let displays = $state<Display[]>([]);
  let bt = $state<BluetoothInfo[]>([]);
  const sendBrightness = throttle((id: string, v: number) => setBrightness(id, v), 120);

  function onDisplay(id: string, e: Event) {
    const v = Number((e.currentTarget as HTMLInputElement).value);
    const d = displays.find((x) => x.id === id);
    if (d) d.level = v;
    sendBrightness(id, v);
  }
  let dragging = false;

  const output = $derived(mixer?.devices.find((d) => d.isDefault)?.name ?? '');
  const input = $derived(mixer?.inputs.find((d) => d.isDefault)?.name ?? '');
  const sendMic = throttle((v: number) => setMicVolume(v));

  function toggleList(which: 'output' | 'input') {
    open = open === which ? null : which;
    outputError = '';
  }

  function onMic(e: Event) {
    const v = Number((e.currentTarget as HTMLInputElement).value);
    if (mixer) mixer.micLevel = v;
    sendMic(v);
  }
  const outputBattery = $derived(batteryForOutput(output, bt));
  const sendMaster = throttle((v: number) => setVolume(v));
  const sendSession = throttle((pid: number, v: number) => setSession(pid, { level: v }));

  async function refresh() {
    if (dragging) return;
    const next = await getMixer();
    if (next && !dragging) mixer = next;
  }

  // Event volume dari luar (keyboard) → perbarui slider master.
  $effect(() => {
    const { level, muted } = master;
    if (mixer && !dragging) mixer.master = { ...mixer.master, level, muted };
  });

  function onMaster(e: Event) {
    const v = Number((e.currentTarget as HTMLInputElement).value);
    if (mixer) mixer.master.level = v;
    sendMaster(v);
  }

  function toggleMaster() {
    if (!mixer) return;
    mixer.master.muted = !mixer.master.muted;
    setMute(mixer.master.muted);
  }

  function onSession(pid: number, e: Event) {
    const v = Number((e.currentTarget as HTMLInputElement).value);
    const s = mixer?.sessions.find((x) => x.pid === pid);
    if (s) s.level = v;
    sendSession(pid, v);
  }

  function toggleSession(pid: number) {
    const s = mixer?.sessions.find((x) => x.pid === pid);
    if (!s) return;
    s.muted = !s.muted;
    setSession(pid, { muted: s.muted });
  }

  function toggleMic() {
    if (!mixer || mixer.micMuted === null) return;
    mixer.micMuted = !mixer.micMuted;
    setMicMute(mixer.micMuted);
  }

  onMount(() => {
    refresh();
    // DDC/CI lambat (±50 ms per monitor): cukup dibaca sekali saat panel dibuka.
    listDisplays().then((d) => (displays = d));
    bluetoothDevices().then((d) => (bt = d));
    // Daftar aplikasi bisa berubah (aplikasi baru mulai bersuara): segarkan selama panel terbuka.
    const id = setInterval(refresh, 2000);
    const stopDrag = () => (dragging = false);
    window.addEventListener('pointerup', stopDrag);
    return () => {
      clearInterval(id);
      window.removeEventListener('pointerup', stopDrag);
    };
  });
</script>

{#snippet speaker(muted: boolean)}
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="M11 5 6 9H3v6h3l5 4z" />
    {#if muted}<path d="m22 9-6 6M16 9l6 6" />{:else}<path d="M15.5 8.5a5 5 0 0 1 0 7" />{/if}
  </svg>
{/snippet}

{#snippet battery(level: number)}
  <svg width="18" height="10" viewBox="0 0 22 12" aria-hidden="true">
    <rect x="0.75" y="0.75" width="18" height="10.5" rx="3" fill="none" stroke="currentColor" stroke-opacity="0.6" stroke-width="1.5" />
    <rect x="2.5" y="2.5" width={Math.max(1.5, (14.5 * level) / 100)} height="7" rx="1.5" fill="currentColor" />
    <rect x="20" y="4" width="1.6" height="4" rx="0.8" fill="currentColor" fill-opacity="0.6" />
  </svg>
{/snippet}

{#snippet mic(muted: boolean)}
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke={muted ? '#ff6961' : 'currentColor'} stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" />{#if muted}<path d="M4 4l16 16" />{/if}
  </svg>
{/snippet}

{#snippet chevron(up: boolean)}
  <svg class="chev" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style:transform={up ? 'rotate(180deg)' : ''}><path d="m6 9 6 6 6-6" /></svg>
{/snippet}

{#snippet deviceList(list: OutputDevice[], label: string, battery: boolean)}
  <div class="devices" role="listbox" aria-label={label}>
    {#each list as d (d.id)}
      <button class={['device', d.isDefault && 'on']} role="option" aria-selected={d.isDefault} onclick={() => chooseOutput(d.id)}>
        <span class="ellipsis">{d.name}</span>
        {#if battery}{@render battBadge(batteryForOutput(d.name, bt))}{/if}
        {#if d.isDefault}<span class="tick" aria-hidden="true">✓</span>{/if}
      </button>
    {:else}
      <p class="muted">Tidak ada perangkat.</p>
    {/each}
  </div>
{/snippet}

{#snippet battBadge(b: number | null)}
  {#if b !== null}
    <span class={['batt', b <= 20 && 'low']} title="Baterai {b}%">{@render battery(b)}{b}%</span>
  {/if}
{/snippet}

{#if mixer}
  <div class="mixer">
    <span class="section first">Perangkat</span>
    <div class="card">
      <div class="row dev-row">
        <span class="name static">
          {@render speaker(false)}<span>Output</span>
        </span>
        <button class="picker" aria-expanded={open === 'output'} aria-label="Pilih perangkat output, sekarang {output}" onclick={() => toggleList('output')}>
          <span class="ellipsis">{output || 'Tidak ada perangkat'}</span>
          {@render battBadge(outputBattery)}
          {@render chevron(open === 'output')}
        </button>
      </div>
      {#if open === 'output'}
        {@render deviceList(mixer.devices, 'Perangkat output', true)}
      {/if}

      {#if mixer.micMuted !== null}
        <div class="row dev-row">
          <button class={['name', mixer.micMuted && 'dim']} aria-pressed={mixer.micMuted} aria-label={mixer.micMuted ? 'Nyalakan mikrofon' : 'Matikan mikrofon'} onclick={toggleMic}>
            {@render mic(mixer.micMuted)}<span>Mikrofon</span>
          </button>
          <button class="picker" aria-expanded={open === 'input'} aria-label="Pilih mikrofon, sekarang {input}" onclick={() => toggleList('input')}>
            <span class="ellipsis">{input || 'Tidak ada mikrofon'}</span>
            {#if mixer.micMuted}<span class="off-tag">Mati</span>{/if}
            {@render chevron(open === 'input')}
          </button>
        </div>
        {#if open === 'input'}
          {@render deviceList(mixer.inputs, 'Mikrofon', false)}
        {/if}
        {#if mixer.micLevel !== null}
          <div class="row">
            <span class="name static sub">Volume mik</span>
            <input class="slider mic" type="range" min="0" max="100" value={mixer.micLevel} style:--p={(mixer.micLevel) / 100} aria-label="Volume mikrofon" disabled={mixer.micMuted} onpointerdown={() => (dragging = true)} oninput={onMic} />
            <span class="num">{mixer.micLevel}</span>
          </div>
        {/if}
      {/if}
      {#if outputError}<p class="muted err">{outputError}</p>{/if}
    </div>

    <span class="section">Volume</span>
    <div class="card">
    <div class="row master">
      <button class="name" aria-label={mixer.master.muted ? 'Nyalakan suara' : 'Bisukan'} onclick={toggleMaster}>
        {@render speaker(mixer.master.muted)}<span>Master</span>
      </button>
      <input class="slider" type="range" min="0" max="100" value={mixer.master.level} style:--p={(mixer.master.level) / 100} aria-label="Volume master" onpointerdown={() => (dragging = true)} oninput={onMaster} />
      <span class="num">{mixer.master.level}</span>
    </div>
    </div>

    <span class="section">Aplikasi</span>
    <div class="card">
    {#each mixer.sessions as s (s.pid)}
      <div class="row">
        <button class={['name', s.muted && 'dim']} aria-label="{s.muted ? 'Nyalakan' : 'Bisukan'} {s.name}" onclick={() => toggleSession(s.pid)}>
          {@render speaker(s.muted)}<span class="ellipsis">{s.name}</span>
        </button>
        <input class="slider" type="range" min="0" max="100" value={s.level} style:--p={(s.level) / 100} aria-label="Volume {s.name}" onpointerdown={() => (dragging = true)} oninput={(e) => onSession(s.pid, e)} />
        <span class="num">{s.level}</span>
      </div>
    {:else}
      <p class="muted">Belum ada aplikasi yang bersuara.</p>
    {/each}
    </div>

    {#if displays.length > 0}
      <span class="section">Kecerahan layar</span>
      <div class="card">
      {#each displays as d (d.id)}
        <div class="row">
          <span class="name sun-name">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#ffd166" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></svg>
            <span class="ellipsis">{d.name}</span>
          </span>
          <input class="slider sun" type="range" min="0" max="100" value={d.level} style:--p={(d.level) / 100} aria-label="Kecerahan {d.name}" oninput={(e) => onDisplay(d.id, e)} />
          <span class="num">{d.level}</span>
        </div>
      {/each}
      </div>
    {/if}
  </div>
{:else}
  <p class="muted">Memuat mixer…</p>
{/if}

<style>
  .mixer {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 6px 14px;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.05);
    border: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.07);
  }
  .section.first {
    margin-top: 0;
  }
  .picker {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 12px;
    border-radius: 10px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.07);
    font-size: 13px;
    color: var(--fg, #fff);
  }
  .picker:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
  }
  .picker .ellipsis {
    flex: 1;
    min-width: 0;
  }
  .chev {
    flex: none;
    color: var(--fg-2, #aeb3bb);
    transition: transform 0.2s;
  }
  .off-tag {
    flex: none;
    padding: 2px 8px;
    border-radius: 8px;
    background: rgba(255, 69, 58, 0.2);
    color: #ff6961;
    font-size: 11px;
    font-weight: 700;
  }
  .name.static {
    cursor: default;
  }
  .name.sub {
    padding-left: 22px;
    font-size: 12px;
    color: var(--fg-2, #aeb3bb);
  }
  .slider.mic {
    background: linear-gradient(90deg, #30d158 calc(var(--t) + (100% - 2 * var(--t)) * var(--p, 0)), rgba(var(--fg-rgb, 255, 255, 255), 0.2) calc(var(--t) + (100% - 2 * var(--t)) * var(--p, 0)));
  }
  .slider.mic::-webkit-slider-thumb {
    background: #30d158;
  }
  .slider:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .err {
    padding: 4px 0 8px;
    color: #ff6961;
  }
  .section {
    margin: 6px 0 -4px 4px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-3, #8b919a);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 38px;
  }
  .row + .row {
    border-top: 1px solid rgba(var(--fg-rgb, 255, 255, 255), 0.05);
  }
  .card > .muted {
    padding: 10px 0;
  }
  .name {
    width: 128px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--fg-1, #d6d9de);
    border-radius: 8px;
  }
  .master .name {
    color: var(--fg, #fff);
    font-weight: 600;
  }
  .name.dim {
    color: var(--fg-3, #7d838c);
  }
  .ellipsis {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .num {
    width: 30px;
    flex: none;
    text-align: right;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .muted {
    margin: 0;
    font-size: 13px;
    color: var(--fg-2, #b8bcc4);
  }

  /* slider tipis ala Windows 11 */
  .slider {
    --t: 7px;
    flex: 1;
    appearance: none;
    height: 6px;
    border-radius: 3px;
    background: linear-gradient(90deg, var(--tint, #60cdff) calc(var(--t) + (100% - 2 * var(--t)) * var(--p, 0)), rgba(var(--fg-rgb, 255, 255, 255), 0.2) calc(var(--t) + (100% - 2 * var(--t)) * var(--p, 0)));
    outline: none;
    cursor: pointer;
  }
  .slider::-webkit-slider-thumb {
    appearance: none;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--tint, #60cdff);
    border: 3px solid #1e2128;
    box-shadow: 0 0 0 1px rgba(var(--fg-rgb, 255, 255, 255), 0.25);
  }
  .slider.sun {
    background: linear-gradient(90deg, #ffd166 calc(var(--t) + (100% - 2 * var(--t)) * var(--p, 0)), rgba(var(--fg-rgb, 255, 255, 255), 0.2) calc(var(--t) + (100% - 2 * var(--t)) * var(--p, 0)));
  }
  .slider.sun::-webkit-slider-thumb {
    background: #ffd166;
  }
  .sun-name {
    cursor: default;
  }
  .devices {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 0 0 8px;
    padding: 4px;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.25);
  }
  .device {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 10px;
    border-radius: 10px;
    font-size: 13px;
    color: var(--fg-1, #d6d9de);
  }
  .device:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
  }
  .device.on {
    color: var(--fg, #fff);
    font-weight: 600;
  }
  .tick {
    color: var(--tint, #60cdff);
  }
  .batt {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: auto;
    font-size: 11px;
    font-weight: 600;
    color: #30d158;
    font-variant-numeric: tabular-nums;
  }
  .batt.low {
    color: #ff6961;
  }
  .slider:focus-visible {
    box-shadow: 0 0 0 2px var(--tint, #60cdff);
  }
</style>
