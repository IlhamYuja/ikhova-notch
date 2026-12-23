<script lang="ts">
  import WeatherIcon from '../components/WeatherIcon.svelte';
  import {
    dayLabel,
    describe,
    round,
    searchPlaces,
    setPlace,
    useDeviceLocation,
    type Place,
    type WeatherState,
  } from '../modules/weather';

  let { weather }: { weather: WeatherState | null } = $props();

  let editing = $state(false);
  let query = $state('');
  let results = $state<Place[]>([]);
  let busy = $state(false);
  let error = $state('');
  let searchTimer: ReturnType<typeof setTimeout> | undefined;

  const showForm = $derived(editing || !weather);
  const now = $derived(weather ? describe(weather.code, weather.isDay) : null);

  function onInput() {
    clearTimeout(searchTimer);
    error = '';
    const q = query.trim();
    if (q.length < 2) {
      results = [];
      return;
    }
    // Tunggu pengguna selesai mengetik sebelum memanggil API.
    searchTimer = setTimeout(async () => {
      busy = true;
      try {
        results = await searchPlaces(q);
        if (results.length === 0) error = 'Kota tidak ditemukan.';
      } catch (e) {
        error = 'Gagal mencari. Periksa koneksi internet.';
      } finally {
        busy = false;
      }
    }, 350);
  }

  async function choose(place: Place) {
    await setPlace(place).catch(() => (error = 'Gagal menyimpan kota.'));
    editing = false;
    query = '';
    results = [];
  }

  async function deviceLocation() {
    busy = true;
    error = '';
    try {
      await useDeviceLocation();
      editing = false;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if showForm}
  <div class="form">
    <div class="head">
      <span class="h">{weather ? 'Ganti kota' : 'Atur lokasi cuaca'}</span>
      {#if weather}<button class="link" onclick={() => (editing = false)}>Batal</button>{/if}
    </div>
    <!-- svelte-ignore a11y_autofocus -->
    <input class="search" type="search" placeholder="Cari kota, mis. Bandung" aria-label="Cari kota" bind:value={query} oninput={onInput} autofocus />
    {#if results.length > 0}
      <div class="results">
        {#each results as place (place.latitude + ',' + place.longitude)}
          <button class="result" onclick={() => choose(place)}>
            <span class="strong">{place.name}</span>
            <span class="muted">{place.detail}</span>
          </button>
        {/each}
      </div>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
    <button class="device" onclick={deviceLocation} disabled={busy}>
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="12" cy="12" r="3" /><path d="M12 2v3M12 19v3M2 12h3M19 12h3" /></svg>
      {busy ? 'Mencari…' : 'Gunakan lokasi perangkat'}
    </button>
  </div>
{:else if weather && now}
  <div class="current">
    <WeatherIcon kind={now.icon} size={52} />
    <div class="temp-block">
      <span class="temp">{round(weather.temperature)}°</span>
      <button class="place" onclick={() => (editing = true)} title="Ganti kota">
        {now.text} · {weather.place.name}
        <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" aria-hidden="true"><path d="M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z" /></svg>
      </button>
    </div>
    <div class="facts">
      <span>Terasa {round(weather.feelsLike)}°</span>
      {#if weather.humidity !== null}<span>Lembap {weather.humidity}%</span>{/if}
      {#if weather.days[0]?.rainChance != null}<span>Hujan {weather.days[0].rainChance}%</span>{/if}
    </div>
  </div>
  <div class="days">
    {#each weather.days as day, i (day.date)}
      <div class="day">
        <span class="muted small">{dayLabel(day.date, i)}</span>
        <WeatherIcon kind={describe(day.code).icon} size={20} />
        <span class="strong">{round(day.max)}°</span>
        <span class="muted small">{round(day.min)}°</span>
      </div>
    {/each}
  </div>
{/if}

<style>
  .strong {
    font-weight: 600;
  }
  .muted {
    color: var(--fg-2, #aeb3bb);
  }
  .small {
    font-size: 12px;
  }

  .current {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .temp-block {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .temp {
    font-size: 40px;
    font-weight: 600;
    line-height: 1.1;
  }
  .place {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--fg-2, #aeb3bb);
    border-radius: 6px;
  }
  .place:hover {
    color: var(--fg, #fff);
  }
  .facts {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
    color: var(--fg-1, #d6d9de);
    text-align: right;
  }
  .days {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 8px;
    margin-top: 16px;
  }
  .day {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 10px 0;
    border-radius: 16px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.09);
    font-size: 14px;
  }

  .form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .h {
    font-size: 14px;
    font-weight: 600;
  }
  .link {
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-2, #aeb3bb);
  }
  .search {
    all: unset;
    box-sizing: border-box;
    height: 38px;
    padding: 0 14px;
    border-radius: 19px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.1);
    font-size: 13px;
    color: var(--fg, #fff);
  }
  .search:focus-visible {
    box-shadow: 0 0 0 2px var(--tint, #60cdff);
  }
  .results {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .result {
    display: flex;
    gap: 8px;
    align-items: baseline;
    padding: 8px 12px;
    border-radius: 12px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.06);
    font-size: 13px;
  }
  .result:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.14);
  }
  .device {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 34px;
    padding: 0 14px;
    border-radius: 17px;
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.12);
    font-size: 12px;
    font-weight: 600;
  }
  .device:hover {
    background: rgba(var(--fg-rgb, 255, 255, 255), 0.2);
  }
  .device:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .error {
    margin: 0;
    font-size: 12px;
    color: #ff8a80;
  }
</style>
