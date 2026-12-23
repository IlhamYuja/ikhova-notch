<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';

  /** Jendela color picker: layar beku + kaca pembesar. Klik = pilih, Esc/klik kanan = batal. */
  const ZOOM = 12;
  const CELLS = 11;
  const LENS = ZOOM * CELLS;

  let src = $state<string | null>(null);
  let mouse = $state({ x: -1000, y: -1000 });
  let hex = $state('#000000');
  let lens: HTMLCanvasElement | undefined = $state();
  let pixels: ImageData | null = null;
  let scale = 1;

  async function load() {
    src = await invoke<string | null>('picker_image').catch(() => null);
    if (!src) return done(null);
    const img = new Image();
    img.src = src;
    await img.decode();
    const canvas = document.createElement('canvas');
    canvas.width = img.naturalWidth;
    canvas.height = img.naturalHeight;
    const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
    ctx.drawImage(img, 0, 0);
    pixels = ctx.getImageData(0, 0, canvas.width, canvas.height);
    scale = img.naturalWidth / window.innerWidth;
  }

  function at(px: number, py: number): [number, number, number] {
    if (!pixels) return [0, 0, 0];
    const x = Math.min(pixels.width - 1, Math.max(0, px));
    const y = Math.min(pixels.height - 1, Math.max(0, py));
    const i = (y * pixels.width + x) * 4;
    return [pixels.data[i], pixels.data[i + 1], pixels.data[i + 2]];
  }

  const toHex = (rgb: [number, number, number]) => '#' + rgb.map((v) => v.toString(16).padStart(2, '0')).join('').toUpperCase();

  function onMove(e: PointerEvent) {
    mouse = { x: e.clientX, y: e.clientY };
    const cx = Math.round(e.clientX * scale);
    const cy = Math.round(e.clientY * scale);
    hex = toHex(at(cx, cy));
    drawLens(cx, cy);
  }

  function drawLens(cx: number, cy: number) {
    const ctx = lens?.getContext('2d');
    if (!ctx) return;
    const half = Math.floor(CELLS / 2);
    for (let dy = -half; dy <= half; dy++) {
      for (let dx = -half; dx <= half; dx++) {
        const [r, g, b] = at(cx + dx, cy + dy);
        ctx.fillStyle = `rgb(${r},${g},${b})`;
        ctx.fillRect((dx + half) * ZOOM, (dy + half) * ZOOM, ZOOM, ZOOM);
      }
    }
    ctx.strokeStyle = 'rgba(255,255,255,0.9)';
    ctx.lineWidth = 2;
    ctx.strokeRect(half * ZOOM, half * ZOOM, ZOOM, ZOOM);
  }

  function done(value: string | null) {
    invoke('picker_done', { hex: value }).catch(() => window.close());
  }

  onMount(() => {
    load();
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && done(null);
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  const lensLeft = $derived(mouse.x + 24 + LENS > window.innerWidth ? mouse.x - 24 - LENS : mouse.x + 24);
  const lensTop = $derived(mouse.y + 24 + LENS + 40 > window.innerHeight ? mouse.y - 24 - LENS - 40 : mouse.y + 24);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions -->
<!-- Layar penuh untuk memilih piksel dengan mouse; Esc ditangani di window. -->
<div
  class="picker"
  onpointermove={onMove}
  onclick={() => done(hex)}
  oncontextmenu={(e) => (e.preventDefault(), done(null))}
  onkeydown={() => {}}
  role="application"
  aria-label="Pilih warna dari layar. Klik untuk memilih, Esc untuk batal."
>
  {#if src}<img class="frozen" {src} alt="" draggable="false" />{/if}
  <div class="lens" style:left="{lensLeft}px" style:top="{lensTop}px">
    <canvas bind:this={lens} width={LENS} height={LENS}></canvas>
    <div class="label"><span class="swatch" style:background={hex}></span>{hex}</div>
  </div>
  <div class="hint">Klik untuk memilih warna · Esc untuk batal</div>
</div>

<style>
  /* Latar hitam html/body dipasang di main.ts khusus jendela picker:
     CSS komponen ini ikut dimuat jendela island, dan :global(body) di sini
     dulu membuat island tampil sebagai kotak hitam. */
  .picker {
    position: fixed;
    inset: 0;
    cursor: crosshair;
    font-family: 'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif;
  }
  .frozen {
    width: 100vw;
    height: 100vh;
    display: block;
    user-select: none;
  }
  .lens {
    position: fixed;
    pointer-events: none;
    border-radius: 16px;
    overflow: hidden;
    background: #1e2128;
    box-shadow:
      0 10px 30px rgba(0, 0, 0, 0.5),
      0 0 0 1px rgba(255, 255, 255, 0.2);
  }
  canvas {
    display: block;
    image-rendering: pixelated;
  }
  .label {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    color: #fff;
    font-size: 13px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .swatch {
    width: 16px;
    height: 16px;
    border-radius: 5px;
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.3);
  }
  .hint {
    position: fixed;
    top: 16px;
    left: 50%;
    transform: translateX(-50%);
    padding: 8px 14px;
    border-radius: 18px;
    background: rgba(20, 22, 28, 0.85);
    color: #fff;
    font-size: 13px;
    pointer-events: none;
  }
</style>
