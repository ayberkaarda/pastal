export interface Tick {
  /** Millimetres from the start of the cloth. */
  readonly at: number;
  /** Centimetres, on the long ticks only. */
  readonly label: number | null;
}

/** Centimetres between two labels, and ticks from one label to the next. */
const STEPS: readonly (readonly [number, number])[] = [
  [1, 10],
  [5, 5],
  [10, 10],
  [20, 4],
  [50, 5],
  [100, 10],
  [200, 4],
  [500, 5],
  [1000, 10]
];
const LABEL_SPACE = 64;

/** The ticks between two places on the cloth. `scale` is pixels per millimetre. */
export function ticks(from: number, to: number, scale: number): Tick[] {
  const [label, parts] = STEPS.find(([cm]) => cm * 10 * scale >= LABEL_SPACE) ?? [2000, 10];
  const step = (label * 10) / parts;
  const result: Tick[] = [];
  for (let i = Math.max(0, Math.ceil(from / step)); i * step <= to; i++) {
    const at = i * step;
    result.push({ at, label: i % parts === 0 ? Math.round(at / 10) : null });
  }
  return result;
}
