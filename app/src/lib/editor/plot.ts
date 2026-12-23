import type { OutputFormat } from '#lib/bindings/OutputFormat.js';
import type { OutputView } from '#lib/bindings/OutputView.js';
import type { PlotLabel } from '#lib/bindings/PlotLabel.js';
import { COLOURS, SANS } from './pen';

/** Everything that a plotter draws, in the millimetres of the marker. */
export interface Plot {
  readonly lines: Path2D;
  readonly labels: readonly PlotLabel[];
  /** Where the paper moves on. */
  readonly stops: readonly number[];
  readonly length: number;
  readonly width: number;
}

/** A part of the plot and where it is drawn, in pixels. */
export interface PlotWindow {
  /** The place on the cloth in the upper left corner. */
  readonly left: number;
  readonly high: number;
  /** Pixels per millimetre. */
  readonly scale: number;
  readonly width: number;
  readonly height: number;
}

/** Lays the frames of the file next to each other, as the plotter does. */
export function plotOf(view: OutputView, format: OutputFormat): Plot | null {
  if (!view.plot || format.kind !== 'plotter') return null;
  const { length, width } = view;
  const step = view.plot.length > 1 ? (format.frame ?? length) : length;
  const middle = format.origin === 'middle' ? [step / 2, width / 2] : [0, 0];
  const lines = new Path2D();
  const labels: PlotLabel[] = [];
  view.plot.forEach((frame, index) => {
    const [dx, dy] = [index * step + (middle[0] ?? 0), middle[1] ?? 0];
    for (const line of frame.lines) {
      line.forEach(([x, y], i) => {
        if (i === 0) lines.moveTo(x + dx, y + dy);
        else lines.lineTo(x + dx, y + dy);
      });
    }
    for (const label of frame.labels) {
      labels.push({ ...label, at: [label.at[0] + dx, label.at[1] + dy] });
    }
  });
  const stops = view.plot.slice(1).map((_, i) => (i + 1) * step);
  return { lines, labels, stops, length, width };
}

/** Draws a part of the plot. `ratio` is device pixels per pixel. */
export function drawPlot(
  context: CanvasRenderingContext2D,
  plot: Plot,
  { left, high, scale, width, height }: PlotWindow,
  ratio: number
): void {
  const place = (x: number, y: number): [number, number] => [(x - left) * scale, (high - y) * scale];
  context.save();
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  const [x0, y0] = place(0, plot.width);
  const [x1, y1] = place(plot.length, 0);
  context.fillStyle = COLOURS.paper;
  context.fillRect(x0, y0, x1 - x0, y1 - y0);
  context.setTransform(
    ratio * scale,
    0,
    0,
    -ratio * scale,
    -left * scale * ratio,
    high * scale * ratio
  );
  context.strokeStyle = COLOURS.ink;
  context.lineWidth = Math.max(1, scale * 0.35) / scale;
  context.lineJoin = 'round';
  context.stroke(plot.lines);
  context.fillStyle = COLOURS.ink;
  context.textAlign = 'center';
  context.textBaseline = 'middle';
  for (const { at, degrees, height: size, text } of plot.labels) {
    if (size * scale < 6) continue;
    const [x, y] = place(at[0], at[1]);
    if (x < -200 || y < -200 || x > width + 200 || y > height + 200) continue;
    context.setTransform(ratio, 0, 0, ratio, x * ratio, y * ratio);
    context.rotate((-degrees * Math.PI) / 180);
    context.font = `400 ${(size * scale) / 0.7}px ${SANS}`;
    context.fillText(text, 0, 0);
  }
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.strokeStyle = COLOURS.rule;
  context.lineWidth = 2;
  context.setLineDash([8, 5]);
  context.beginPath();
  for (const stop of plot.stops) {
    const [x] = place(stop, 0);
    context.moveTo(x, y0);
    context.lineTo(x, y1);
  }
  context.stroke();
  context.restore();
}
