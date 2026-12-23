import type { SheetsView } from '#lib/bindings/SheetsView.js';

/** One sheet of a marker, counted from the start and the upper side of the cloth. */
export interface SheetAt {
  readonly row: number;
  readonly column: number;
}

/** The name that is printed on the sheet, for example B8. */
export function sheetName({ row, column }: SheetAt): string {
  return `${String.fromCharCode(65 + row)}${column + 1}`;
}

/** The page of the file. Page 0 has the square to measure. */
export function pageOf(sheets: SheetsView, { row, column }: SheetAt): number {
  return 1 + row * sheets.columns + column;
}

/** Millimetres from one sheet to the next. */
export function stepOf(sheets: SheetsView): { readonly x: number; readonly y: number } {
  const lost = 2 * sheets.margin + sheets.overlap;
  return { x: sheets.paper_width - lost, y: sheets.paper_height - lost };
}

/** What all sheets cover together. */
export function coverOf(sheets: SheetsView): { readonly x: number; readonly y: number } {
  const step = stepOf(sheets);
  return { x: sheets.columns * step.x + sheets.overlap, y: sheets.rows * step.y + sheets.overlap };
}

/** Where a sheet begins on the picture. Neighbours meet in the middle of their overlap. */
export function edgesOf(count: number, step: number, overlap: number): number[] {
  return Array.from({ length: count + 1 }, (_, i) => {
    if (i === 0) return 0;
    return i === count ? count * step + overlap : i * step + overlap / 2;
  });
}

function clamp(value: number, count: number): number {
  return Math.min(count - 1, Math.max(0, value));
}

/** The sheet next to another one, or the same at the border. */
export function neighbour(sheets: SheetsView, at: SheetAt, down: number, right: number): SheetAt {
  return { row: clamp(at.row + down, sheets.rows), column: clamp(at.column + right, sheets.columns) };
}

/** The sheet under a point, in millimetres from the upper left corner. */
export function sheetUnder(sheets: SheetsView, x: number, y: number): SheetAt {
  const step = stepOf(sheets);
  const half = sheets.overlap / 2;
  return {
    row: clamp(Math.floor((y - half) / step.y), sheets.rows),
    column: clamp(Math.floor((x - half) / step.x), sheets.columns)
  };
}
