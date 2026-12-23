import type { SheetsView } from '#lib/bindings/SheetsView.js';
import { edgesOf, stepOf, type SheetAt } from '#lib/model/sheets.js';
import { RULER } from './camera';
import { drawCloth } from './drawCloth';
import { drawItems } from './drawPieces';
import { COLOURS, SANS, toPixels, type Pen } from './pen';
import type { Scene } from './scene';

/** Space for the numbers above the sheets and the letters beside them. */
export const HEADS = { top: 28, left: 30 } as const;

const NUMBER_STEPS = [1, 2, 5, 10, 20, 50];

/** The marker with the borders of its sheets. */
export function drawSheets(
  context: CanvasRenderingContext2D,
  scene: Scene,
  sheets: SheetsView,
  chosen: SheetAt,
  size: { readonly width: number; readonly height: number; readonly scale: number },
  ratio: number
): void {
  const { width, height, scale } = size;
  const camera = {
    scale,
    left: -HEADS.left / scale,
    high: scene.width + (HEADS.top - RULER) / scale
  };
  const frame = { width, height, length: scene.length, across: scene.width };
  const pen: Pen = { context, camera, frame, ratio };
  drawCloth(pen, scene);
  const patterned = scene.repeatX !== null || scene.repeatY !== null;
  drawItems(pen, scene.items, () => ({ violated: false, selected: false, patterned }));
  toPixels(pen);

  const step = stepOf(sheets);
  const columns = edgesOf(sheets.columns, step.x, sheets.overlap).map((x) => HEADS.left + x * scale);
  const rows = edgesOf(sheets.rows, step.y, sheets.overlap).map((y) => HEADS.top + y * scale);
  const [left, right] = [columns[0] ?? 0, columns.at(-1) ?? 0];
  const [top, bottom] = [rows[0] ?? 0, rows.at(-1) ?? 0];
  context.strokeStyle = COLOURS.ink;
  context.lineWidth = columns.length * rows.length > 120 ? 1 : 1.6;
  context.beginPath();
  for (const x of columns) {
    context.moveTo(x, top);
    context.lineTo(x, bottom);
  }
  for (const y of rows) {
    context.moveTo(left, y);
    context.lineTo(right, y);
  }
  context.stroke();

  const [x0, x1] = [columns[chosen.column] ?? 0, columns[chosen.column + 1] ?? 0];
  const [y0, y1] = [rows[chosen.row] ?? 0, rows[chosen.row + 1] ?? 0];
  // Like a text marker: what lies below stays readable.
  context.globalCompositeOperation = 'multiply';
  context.fillStyle = COLOURS.marker;
  context.fillRect(x0, y0, x1 - x0, y1 - y0);
  context.globalCompositeOperation = 'source-over';
  context.lineWidth = 5;
  context.strokeRect(x0, y0, x1 - x0, y1 - y0);

  context.fillStyle = COLOURS.ink;
  context.textAlign = 'center';
  context.textBaseline = 'middle';
  const every = NUMBER_STEPS.find((n) => n * step.x * scale >= 26) ?? 100;
  for (let i = 0; i < sheets.columns; i++) {
    const own = i === chosen.column;
    if (!own && (i + 1) % every !== 0 && i !== 0) continue;
    if (!own && every > 1 && Math.abs(i - chosen.column) * step.x * scale < 26) continue;
    context.font = `${own ? 800 : 600} 17px ${SANS}`;
    const middle = ((columns[i] ?? 0) + (columns[i + 1] ?? 0)) / 2;
    context.fillText(String(i + 1), middle, HEADS.top / 2 - 1);
  }
  for (let i = 0; i < sheets.rows; i++) {
    const own = i === chosen.row;
    if (!own && step.y * scale < 20 && i % 2 !== 0) continue;
    context.font = `${own ? 800 : 600} 17px ${SANS}`;
    context.fillText(String.fromCharCode(65 + i), 12, ((rows[i] ?? 0) + (rows[i + 1] ?? 0)) / 2);
  }
}
