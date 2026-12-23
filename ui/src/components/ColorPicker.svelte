<script lang="ts">
  /**
   * Pemilih warna di dalam halaman (pengganti <input type="color">): pemilih warna bawaan
   * WebView2 membuka jendela sistem di pojok layar dan mengunci jendela aplikasi.
   */
  let {
    value,
    onchange,
    label = 'Warna lain',
    size = 22,
  }: { value: string; onchange: (hex: string) => void; label?: string; size?: number } = $props();

  let open = $state(false);
  let h = $state(0);
  let s = $state(1);
  let v = $state(1);
  let hexText = $state('');
  let root = $state<HTMLSpanElement | null>(null);
  let up = $state(true);

  function hexToHsv(hex: string): [number, number, number] {
    const n = parseInt(hex.replace('#', '').padEnd(6, '0').slice(0, 6), 16);
    const r = ((n >> 16) & 255) / 255;
    const g = ((n >> 8) & 255) / 255;
    const b = (n & 255) / 255;
    const max = Math.max(r, g, b);
    const d = max - Math.min(r, g, b);
    let hue = 0;
    if (d) {
      if (max === r) hue = ((g - b) / d) % 6;
      else if (max === g) hue = (b - r) / d + 2;
      else hue = (r - g) / d + 4;
      hue *= 60;
      if (hue < 0) hue += 360;
    }
    return [hue, max ? d / max : 0, max];
  }

  function hsvToHex(hue: number, sat: number, val: number): string {
    const f = (k: number) => {
      const kk = (k + hue / 60) % 6;
      return val - val * sat * Math.max(0, Math.min(kk, 4 - kk, 1));
    };
    return '#' + [f(5), f(3), f(1)].map((x) => Math.round(x * 255).toString(16).padStart(2, '0')).join('');
  }

  const current = $derived(hsvToHex(h, s, v));

  function toggle() {
    if (!open) {
      [h, s, v] = hexToHsv(value || '#000000');
      hexText = value;
      // Buka ke atas bila ada ruang, selain itu ke bawah.
      const rect = root?.getBoundingClientRect();
      up = !rect || rect.top > 250;
    }
    open = !open;
  }

  function commit() {
    hexText = current;
    onchange(current);
  }

  function drag(e: PointerEvent, el: HTMLElement, fn: (x: number, y: number) => void) {
    e.preventDefault();
    e.stopPropagation();
    el.setPointerCapture(e.pointerId);
    const at = (ev: PointerEvent) => {
      const r = el.getBoundingClientRect();
      fn(Math.min(1, Math.max(0, (ev.clientX - r.left) / r.width)), Math.min(1, Math.max(0, (ev.clientY - r.top) / r.height)));
    };
    at(e);
    const move = (ev: PointerEvent) => at(ev);
    const end = () => {
      el.removeEventListener('pointermove', move);
      el.removeEventListener('pointerup', end);
      commit();
    };
    el.addEventListener('pointermove', move);
    el.addEventListener('pointerup', end);
  }

  function onHex(e: Event) {
    const t = (e.currentTarget as HTMLInputElement).value.trim();
    hexText = t;
    const m = t.match(/^#?([0-9a-f]{6})$/i);
    if (m) {
      [h, s, v] = hexToHsv(m[1]);
      onchange('#' + m[1].toLowerCase());
    }
  }

  function onOutside(e: PointerEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
</script>

<svelte:window onpointerdown={onOutside} />

<span class="cp" bind:this={root}>
  <button
    type="button"
    class={['trigger', open && 'on']}
    style:width="{size}px"
    style:height="{size}px"
    style:--c={value}
    aria-label={label}
    aria-expanded={open}
    title={label}
    onclick={toggle}
  ></button>
  {#if open}
    <div class={['pop', up ? 'up' : 'down']} role="dialog" aria-label="Pilih warna">
      <div
        class="sv"
        style:background-color="hsl({h} 100% 50%)"
        role="slider"
        tabindex="0"
        aria-label="Kecerahan dan kepekatan"
        aria-valuenow={Math.round(s * 100)}
        onpointerdown={(e) => drag(e, e.currentTarget as HTMLElement, (x, y) => ((s = x), (v = 1 - y)))}
      >
        <span class="knob" style:left="{s * 100}%" style:top="{(1 - v) * 100}%" style:background={current}></span>
      </div>
      <div
        class="hue"
        role="slider"
        tabindex="0"
        aria-label="Warna"
        aria-valuenow={Math.round(h)}
        onpointerdown={(e) => drag(e, e.currentTarget as HTMLElement, (x) => (h = x * 360))}
      >
        <span class="hknob" style:left="{(h / 360) * 100}%"></span>
      </div>
      <div class="row">
        <span class="swatch" style:background={current}></span>
        <input class="hex" value={hexText} oninput={onHex} aria-label="Kode warna" spellcheck="false" maxlength="7" />
        <button type="button" class="ok" onclick={() => (commit(), (open = false))}>OK</button>
      </div>
    </div>
  {/if}
</span>

<style>
  .cp {
    position: relative;
    display: inline-flex;
  }
  .trigger {
    all: unset;
    box-sizing: border-box;
    border-radius: 50%;
    cursor: pointer;
    background:
      radial-gradient(circle, var(--c) 0 38%, transparent 40%),
      conic-gradient(#ff5f57, #febc2e, #28c840, #3fa7ff, #a873ff, #ff5f9e, #ff5f57);
    box-shadow: inset 0 0 0 1.5px rgba(255, 255, 255, 0.25);
  }
  .trigger.on,
  .trigger:focus-visible {
    box-shadow:
      0 0 0 2px #0a0b0e,
      0 0 0 4px #60cdff;
  }
  .pop {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    z-index: 50;
    width: 220px;
    padding: 12px;
    border-radius: 18px;
    background: var(--island-bg, #16181d);
    box-shadow:
      0 16px 40px rgba(0, 0, 0, 0.55),
      inset 0 0 0 1px rgba(255, 255, 255, 0.08);
    cursor: default;
  }
  .pop.up {
    bottom: calc(100% + 10px);
  }
  .pop.down {
    top: calc(100% + 10px);
  }
  .sv {
    position: relative;
    height: 130px;
    border-radius: 10px;
    background-image: linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, transparent);
    cursor: crosshair;
    touch-action: none;
  }
  .knob {
    position: absolute;
    width: 14px;
    height: 14px;
    margin: -7px 0 0 -7px;
    border-radius: 50%;
    box-shadow:
      0 0 0 2px #fff,
      0 1px 4px rgba(0, 0, 0, 0.5);
    pointer-events: none;
  }
  .hue {
    position: relative;
    height: 12px;
    margin-top: 12px;
    border-radius: 6px;
    background: linear-gradient(to right, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00);
    cursor: pointer;
    touch-action: none;
  }
  .hknob {
    position: absolute;
    top: 50%;
    width: 14px;
    height: 14px;
    margin: -7px 0 0 -7px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.5);
    pointer-events: none;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
  }
  .swatch {
    flex: none;
    width: 26px;
    height: 26px;
    border-radius: 8px;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.15);
  }
  .hex {
    flex: 1;
    min-width: 0;
    height: 28px;
    padding: 0 8px;
    border: none;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
    font: inherit;
    font-size: 12px;
    font-family: ui-monospace, Consolas, monospace;
    text-transform: lowercase;
  }
  .hex:focus {
    outline: 1.5px solid #60cdff;
  }
  .ok {
    all: unset;
    height: 28px;
    padding: 0 12px;
    border-radius: 8px;
    background: #60cdff;
    color: #04121c;
    font-size: 12px;
    font-weight: 700;
    display: flex;
    align-items: center;
    cursor: pointer;
  }
</style>
