/** Warna aksen bawaan bila cover tidak ada atau terlalu pudar. */
export const DEFAULT_ACCENT = '#ff8a3d';

/**
 * Ambil warna paling "hidup" dari cover album: gambar diperkecil ke 24×24,
 * piksel yang jenuh dan cukup terang diberi bobot lebih, lalu dirata-rata.
 * Hasil dicerahkan seperlunya agar terbaca di atas kapsul gelap.
 */
export async function accentFromImage(src: string): Promise<string> {
  try {
    const img = new Image();
    img.src = src;
    await img.decode();
    const size = 24;
    const canvas = document.createElement('canvas');
    canvas.width = size;
    canvas.height = size;
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    if (!ctx) return DEFAULT_ACCENT;
    ctx.drawImage(img, 0, 0, size, size);
    const data = ctx.getImageData(0, 0, size, size).data;

    let r = 0;
    let g = 0;
    let b = 0;
    let weight = 0;
    for (let i = 0; i < data.length; i += 4) {
      const pr = data[i] / 255;
      const pg = data[i + 1] / 255;
      const pb = data[i + 2] / 255;
      const max = Math.max(pr, pg, pb);
      const min = Math.min(pr, pg, pb);
      const sat = max === 0 ? 0 : (max - min) / max;
      if (sat < 0.25 || max < 0.3) continue;
      const w = sat * sat * max;
      r += pr * w;
      g += pg * w;
      b += pb * w;
      weight += w;
    }
    if (weight === 0) return DEFAULT_ACCENT;
    return brighten(r / weight, g / weight, b / weight);
  } catch {
    return DEFAULT_ACCENT;
  }
}

/** Naikkan kecerahan hingga komponen tertinggi ≥ 0.85 (tetap mempertahankan rona). */
function brighten(r: number, g: number, b: number): string {
  const max = Math.max(r, g, b, 0.001);
  const k = max < 0.85 ? 0.85 / max : 1;
  const to = (v: number) => Math.round(Math.min(1, v * k) * 255);
  return `rgb(${to(r)}, ${to(g)}, ${to(b)})`;
}
