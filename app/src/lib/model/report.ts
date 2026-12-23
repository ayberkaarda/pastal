import type { Quantities } from '#lib/bindings/Quantities.js';
import type { ReportView } from '#lib/bindings/ReportView.js';

/** The report with its colours as they were entered. */
export function inOrder(report: ReportView, order: readonly Quantities[]): ReportView {
  const names = [...new Set(order.map((line) => line.colour))];
  const place = (name: string): number => {
    const at = names.indexOf(name);
    return at < 0 ? names.length : at;
  };
  const colours = report.colours.toSorted((a, b) => place(a.colour) - place(b.colour));
  return { ...report, colours };
}

/** The cloth of one colour in millimetres, by what it is used for. */
export interface ColourShare {
  readonly colour: string;
  readonly pieces: number;
  readonly gaps: number;
  readonly ends: number;
  readonly cloth: number;
}

/** Divides the cloth of every colour with the used share of its markers. */
export function sharesOf({ colours, lays, end_loss, plies }: ReportView): ColourShare[] {
  const perPly = plies > 0 ? end_loss / plies : 0;
  return colours.map((entry) => {
    const { colour, cloth } = entry;
    const pieces = lays.reduce((sum, { plies: all, length, efficiency }) => {
      const own = all.find((ply) => ply.colour === colour)?.plies ?? 0;
      return sum + (own * length * efficiency) / 100;
    }, 0);
    const ends = entry.plies * perPly;
    return { colour, pieces, ends, gaps: Math.max(0, cloth - pieces - ends), cloth };
  });
}

/** Round numbers from zero to behind the largest value, for an axis. */
export function axisOf(largest: number, most = 8): number[] {
  if (!(largest > 0)) return [0, 1];
  const rough = largest / most;
  const power = 10 ** Math.floor(Math.log10(rough));
  const step = ([1, 2, 5, 10].find((factor) => factor * power >= rough - 1e-9) ?? 10) * power;
  const count = Math.ceil(largest / step - 1e-9);
  return Array.from({ length: count + 1 }, (_, i) => Number((i * step).toPrecision(12)));
}

/** How often a pattern is cut in every size. */
export interface PieceCounts {
  readonly name: string;
  readonly bySize: Readonly<Record<string, number>>;
  readonly count: number;
  /** Square millimetres of all of them. */
  readonly area: number;
}

/** Joins the sizes of a pattern. Pieces without a size have an empty one. */
export function pieceCounts({ pieces }: ReportView): PieceCounts[] {
  const patterns = new Map<string, PieceCounts>();
  for (const { name, size, count, area } of pieces) {
    const known = patterns.get(name) ?? { name, bySize: {}, count: 0, area: 0 };
    const key = size ?? '';
    patterns.set(name, {
      name,
      bySize: { ...known.bySize, [key]: (known.bySize[key] ?? 0) + count },
      count: known.count + count,
      area: known.area + count * area
    });
  }
  return [...patterns.values()];
}
