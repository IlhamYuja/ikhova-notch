/**
 * Kurva pegas dalam bentuk CSS linear(), dihitung dari pegas teredam:
 *   x(t) = 1 - e^(-ζωt) (cos(ω_d t) + (ζω/ω_d) sin(ω_d t))
 *
 * SPRING: ζ = 0.62, ω = 22, 620 ms → pantulan ±8% (untuk ukuran).
 * SOFT:   ζ = 0.80, ω = 24, 500 ms → pantulan ±1.5% (untuk sudut, slider).
 */
export const SPRING =
  'linear(0, 0.05, 0.172, 0.33, 0.496, 0.653, 0.788, 0.896, 0.977, 1.032, 1.065, 1.081, 1.083, 1.077, 1.066, 1.052, 1.039, 1.026, 1.015, 1.007, 1.001, 0.996, 0.994, 0.993, 0.993, 0.994, 0.995, 0.996, 0.997, 0.998, 0.999, 1)';

export const SOFT =
  'linear(0, 0.038, 0.13, 0.249, 0.376, 0.498, 0.61, 0.706, 0.787, 0.852, 0.903, 0.941, 0.969, 0.988, 1.001, 1.009, 1.013, 1.015, 1.014, 1.012, 1.008, 1.005, 1.003, 1.001, 1)';

export const SPRING_MS = 620;
export const SOFT_MS = 500;

/** Transition CSS untuk kapsul; kosong bila pengguna mematikan animasi Windows. */
export function islandTransition(reduceMotion: boolean): string {
  if (reduceMotion) return 'none';
  return [
    `width ${SPRING_MS}ms ${SPRING}`,
    `height ${SPRING_MS}ms ${SPRING}`,
    `border-radius ${SOFT_MS}ms ${SOFT}`,
    'transform 250ms ease',
  ].join(', ');
}
