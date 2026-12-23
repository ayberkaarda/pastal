import type { Quantities } from '#lib/bindings/Quantities.js';

/** A row of the order table: one colour in all sizes. */
export interface Row {
  readonly id: number;
  readonly colour: string;
  /** What was typed, so that a wrong entry stays visible. */
  readonly cells: Readonly<Record<string, string>>;
}

let nextId = 0;

export function newRow(colour: string, cells: Row['cells'] = {}): Row {
  nextId += 1;
  return { id: nextId, colour, cells };
}

export function rowsOf(lines: readonly Quantities[]): Row[] {
  const colours = new Map<string, Record<string, string>>();
  for (const { colour, size, quantity } of lines) {
    const cells = colours.get(colour) ?? {};
    cells[size] = String(quantity);
    colours.set(colour, cells);
  }
  return [...colours].map(([colour, cells]) => newRow(colour, cells));
}

export function quantityAt(lines: readonly Quantities[], colour: string, size: string): number {
  return lines.find((line) => line.colour === colour && line.size === size)?.quantity ?? 0;
}

/** Cells that were copied from a spreadsheet: tabs between cells, one line per row. */
export function parseCells(text: string): string[][] {
  const lines = text.replace(/\r/g, '').replace(/\n+$/, '').split('\n');
  return lines.map((line) => line.split('\t').map((cell) => cell.trim()));
}
