/** Bunyi notifikasi singkat lewat Web Audio (tanpa file suara). */
let ctx: AudioContext | null = null;

export function chime(kind: 'reminder' | 'timer' = 'reminder') {
  try {
    ctx ??= new AudioContext();
    const notes = kind === 'reminder' ? [880, 1175] : [988, 784, 988];
    notes.forEach((freq, i) => {
      const t = ctx!.currentTime + i * 0.18;
      const osc = ctx!.createOscillator();
      const gain = ctx!.createGain();
      osc.type = 'sine';
      osc.frequency.value = freq;
      gain.gain.setValueAtTime(0.0001, t);
      gain.gain.exponentialRampToValueAtTime(0.18, t + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.35);
      osc.connect(gain).connect(ctx!.destination);
      osc.start(t);
      osc.stop(t + 0.4);
    });
  } catch {
    // Audio tidak tersedia: notifikasi visual tetap muncul.
  }
}
