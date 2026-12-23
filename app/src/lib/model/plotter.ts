import type { OriginName } from '#lib/bindings/OriginName.js';

export interface PlotterSettings {
  readonly pen: number;
  /** Centimetres per second, or null for the speed that the plotter is set to. */
  readonly speed: number | null;
  readonly origin: OriginName;
  /** Millimetres after which the paper moves on, or null to plot in one go. */
  readonly frame: number | null;
}

export const DEFAULT_PLOTTER: PlotterSettings = { pen: 1, speed: null, origin: 'corner', frame: null };

function numberIn(value: unknown, min: number, max: number): number | null {
  return typeof value === 'number' && value >= min && value <= max ? value : null;
}

/** Reads remembered settings. Whatever cannot be used is replaced by its default. */
export function readPlotter(text: string | null): PlotterSettings {
  let found: unknown;
  try {
    found = JSON.parse(text ?? 'null');
  } catch {
    found = null;
  }
  if (typeof found !== 'object' || found === null) return DEFAULT_PLOTTER;
  const { pen, speed, origin, frame } = found as Readonly<Record<string, unknown>>;
  const whole = (value: number | null): number | null => (Number.isInteger(value) ? value : null);
  return {
    pen: whole(numberIn(pen, 1, 8)) ?? DEFAULT_PLOTTER.pen,
    speed: whole(numberIn(speed, 1, 100)),
    origin: origin === 'middle' ? 'middle' : 'corner',
    frame: numberIn(frame, 200, 100_000)
  };
}
