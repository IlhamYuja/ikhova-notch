<script lang="ts">
  import { onMount } from 'svelte';
  import ScreenTimeView from './ScreenTimeView.svelte';
  import TaskView from './TaskView.svelte';
  import {
    gb,
    notificationsDisable,
    notificationsEnable,
    notificationsEnabled,
    notificationsStatus,
    rate,
    sysStats,
    bluetoothDevices,
    type BluetoothInfo,
    type NetworkState,
    type NotifStatus,
    type PrivacyState,
    type SysStats,
  } from '../modules/status';

  let { privacy, network }: { privacy: PrivacyState; network: NetworkState | null } = $props();

  let view = $state<'ringkasan' | 'screentime' | 'tasks'>('ringkasan');
  let stats = $state<SysStats | null>(null);
  let notifOn = $state(false);
  let notifStatus = $state<NotifStatus>('unspecified');
  let notifBusy = $state(false);
  let bt = $state<BluetoothInfo[]>([]);

  const ramPct = $derived(stats ? (stats.ramUsed / stats.ramTotal) * 100 : 0);
  const cameraApps = $derived(privacy.camera.join(', '));
  const micApps = $derived(privacy.microphone.join(', '));

  async function toggleNotifications() {
    notifBusy = true;
    try {
      if (notifOn) {
        await notificationsDisable();
        notifOn = false;
      } else {
        notifStatus = await notificationsEnable();
        notifOn = notifStatus === 'allowed';
      }
    } catch {
      notifStatus = 'unavailable';
    } finally {
      notifBusy = false;
    }
  }

  onMount(() => {
    const tick = async () => (stats = await sysStats());
    tick();
    const id = setInterval(tick, 1500);
    notificationsEnabled().then((v) => (notifOn = v));
    bluetoothDevices().then((d) => (bt = d));
    notificationsStatus().then((s) => (notifStatus = s));
    return () => clearInterval(id);
  });
</script>

<div class="subtabs" role="tablist" aria-label="Tampilan sistem">
  {#each [['ringkasan', 'Ringkasan'], ['screentime', 'Screen time'], ['tasks', 'Task manager']] as [id, label] (id)}
    <button role="tab" aria-selected={view === id} class={[view === id && 'on']} onclick={() => (view = id as typeof view)}>{label}</button>
  {/each}
</div>

{#if view === 'screentime'}
  <ScreenTimeView />
{:else if view === 'tasks'}
  <TaskView />
{:else}
<div class="gauges">
  <div class="gauge">
    <span class="label">CPU</span>
    <span class="value">{stats ? Math.round(stats.cpu) : '–'}%</span>
    <span class="bar"><span style:width="{stats?.cpu ?? 0}%"></span></span>
  </div>
  <div class="gauge">
    <span class="label">RAM</span>
    <span class="value">{stats ? `${gb(stats.ramUsed)} / ${gb(stats.ramTotal)} GB` : '–'}</span>
    <span class="bar"><span class={[ramPct > 85 && 'warn']} style:width="{ramPct}%"></span></span>
  </div>
  <div class="gauge">
    <span class="label">Jaringan</span>
    <span class="value small">↓ {stats ? rate(stats.down) : '–'}</span>
    <span class="value small">↑ {stats ? rate(stats.up) : '–'}</span>
  </div>
</div>

<div class="rows">
  <div class="row">
    <span class={['dot', privacy.camera.length > 0 && 'on']} style:--c="#30d158"></span>
    <span class="grow">Kamera</span>
    <span class="muted ellipsis">{cameraApps || 'Tidak dipakai'}</span>
  </div>
  <div class="row">
    <span class={['dot', privacy.microphone.length > 0 && 'on']} style:--c="#ff9f0a"></span>
    <span class="grow">Mikrofon</span>
    <span class="muted ellipsis">{micApps || 'Tidak dipakai'}</span>
  </div>
  <div class="row">
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke={network?.connected ? '#60cdff' : '#7d838c'} stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M2 8.8a15 15 0 0 1 20 0M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 19.5h.01" /></svg>
    <span class="grow">Jaringan</span>
    <span class="muted ellipsis">{network ? (network.connected ? (network.ssid ?? (network.wifi ? 'Wi-Fi' : 'Kabel')) : 'Tidak terhubung') : '–'}</span>
  </div>
  {#each bt as d (d.address)}
    <div class="row">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#60cdff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m7 7 10 10-5 5V2l5 5L7 17" /></svg>
      <span class="grow ellipsis">{d.name}</span>
      {#if d.battery !== null}
        <span class={['bt-batt', d.battery <= 20 && 'low']}>
          <span class="bt-bar"><span style:width="{d.battery}%"></span></span>{d.battery}%
        </span>
      {:else}
        <span class="muted">Tersambung</span>
      {/if}
    </div>
  {:else}
    <div class="row">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#7d838c" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m7 7 10 10-5 5V2l5 5L7 17" /></svg>
      <span class="grow">Bluetooth</span>
      <span class="muted">Tidak ada perangkat tersambung</span>
    </div>
  {/each}
  <div class="row">
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9" /><path d="M10.3 21a1.9 1.9 0 0 0 3.4 0" /></svg>
    <span class="grow">Notifikasi Windows di island</span>
    <button class={['switch', notifOn && 'on']} role="switch" aria-checked={notifOn} aria-label="Notifikasi Windows di island" disabled={notifBusy} onclick={toggleNotifications}><span></span></button>
  </div>
  {#if !notifOn && (notifStatus === 'denied' || notifStatus === 'unavailable')}
    <p class="muted note">
      {notifStatus === 'denied'
        ? 'Akses ditolak. Izinkan di Pengaturan Windows › Privasi & keamanan › Notifikasi.'
        : 'Windows tidak mengizinkan aplikasi ini membaca notifikasi (butuh versi paket MSIX).'}
    </p>
  {/if}
</div>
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
  .bt-batt {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
    color: #30d158;
    font-variant-numeric: tabular-nums;
  }
  .bt-batt.low {
    color: #ff6961;
  }
  .bt-bar {
    width: 26px;
    height: 10px;
    padding: 1.5px;
    border-radius: 3px;
    border: 1.5px solid currentColor;
    box-sizing: border-box;
    display: inline-flex;
  }
  .bt-bar > span {
    display: block;
    border-radius: 1px;
    background: currentColor;
  }
  .gauges {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }
  .gauge {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px 12px;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.08);
  }
  .label {
    font-size: 11px;
    color: var(--fg-2, #aeb3bb);
    font-weight: 600;
  }
  .value {
    font-size: 15px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .value.small {
    font-size: 12px;
  }
  .bar {
    height: 4px;
    border-radius: 2px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.15);
    overflow: hidden;
    margin-top: 2px;
  }
  .bar > span {
    display: block;
    height: 100%;
    background: var(--tint, #60cdff);
    transition: width 0.6s ease;
  }
  .bar > span.warn {
    background: #ff9f0a;
  }
  .rows {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-top: 12px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 34px;
    font-size: 13px;
  }
  .grow {
    flex: 1;
  }
  .muted {
    color: var(--fg-2, #aeb3bb);
    font-size: 12px;
  }
  .ellipsis {
    max-width: 220px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .note {
    margin: 2px 0 0;
    line-height: 1.5;
  }
  .dot {
    width: 10px;
    height: 10px;
    margin: 0 2px;
    border-radius: 5px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.2);
  }
  .dot.on {
    background: var(--c);
    box-shadow: 0 0 8px var(--c);
  }
  .switch {
    width: 40px;
    height: 24px;
    border-radius: 12px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.2);
    position: relative;
    transition: background 0.2s ease;
  }
  .switch > span {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 18px;
    height: 18px;
    border-radius: 9px;
    background: #fff;
    transition: transform 0.2s ease;
  }
  .switch.on {
    background: var(--tint, #60cdff);
  }
  .switch.on > span {
    transform: translateX(16px);
  }
  .switch:disabled {
    opacity: 0.6;
  }
</style>
