import { expect, test } from 'vitest';
import type { ReportView } from '#lib/bindings/ReportView.js';
import type { SheetsView } from '#lib/bindings/SheetsView.js';
import { DEFAULT_PLOTTER, readPlotter } from './plotter';
import { axisOf, pieceCounts, sharesOf } from './report';
import { judgeScale } from './scale';
import { coverOf, edgesOf, neighbour, pageOf, sheetName, sheetUnder, stepOf } from './sheets';

test('remembered settings of a plotter are only used if they make sense', () => {
  const good = { pen: 3, speed: 40, origin: 'middle', frame: 1200 };
  expect(readPlotter(JSON.stringify(good))).toEqual(good);
  for (const text of [null, '', '{', '[]', '7', 'null', '"x"']) {
    expect(readPlotter(text)).toEqual(DEFAULT_PLOTTER);
  }
  expect(readPlotter('{"pen":9,"speed":4.5,"origin":"left","frame":10}')).toEqual(DEFAULT_PLOTTER);
  expect(readPlotter('{"pen":"2","frame":500}')).toEqual({ ...DEFAULT_PLOTTER, frame: 500 });
});

test('the measured square tells the scale of everything', () => {
  for (const right of [100, 99.5, 100.5]) expect(judgeScale(right)).toEqual({ kind: 'right' });
  expect(judgeScale(97)).toEqual({ kind: 'smaller', percent: 3 });
  expect(judgeScale(104)).toEqual({ kind: 'larger', percent: 4 });
  expect(judgeScale(100.6).kind).toBe('larger');
  for (const slip of [0, 9.7, 1000]) expect(judgeScale(slip)).toEqual({ kind: 'unlikely' });
});

const A3: SheetsView = {
  columns: 19,
  rows: 4,
  paper_width: 297,
  paper_height: 420,
  margin: 10,
  overlap: 10
};

test('sheets have the names and pages of the file', () => {
  expect(sheetName({ row: 1, column: 7 })).toBe('B8');
  expect(pageOf(A3, { row: 0, column: 0 })).toBe(1);
  expect(pageOf(A3, { row: 1, column: 7 })).toBe(27);
  expect(stepOf(A3)).toEqual({ x: 267, y: 390 });
  expect(coverOf(A3)).toEqual({ x: 19 * 267 + 10, y: 4 * 390 + 10 });
  expect(edgesOf(3, 267, 10)).toEqual([0, 272, 539, 811]);
});

test('a point of the picture belongs to one sheet', () => {
  expect(sheetUnder(A3, 0, 0)).toEqual({ row: 0, column: 0 });
  expect(sheetUnder(A3, 271, 394)).toEqual({ row: 0, column: 0 });
  expect(sheetUnder(A3, 273, 396)).toEqual({ row: 1, column: 1 });
  expect(sheetUnder(A3, 1e9, 1e9)).toEqual({ row: 3, column: 18 });
  expect(neighbour(A3, { row: 0, column: 18 }, -1, 1)).toEqual({ row: 0, column: 18 });
  expect(neighbour(A3, { row: 0, column: 0 }, 1, 0)).toEqual({ row: 1, column: 0 });
});

test('the cloth of a colour is divided by the markers it lies on', () => {
  const lay = (length: number, efficiency: number, plies: Record<string, number>) => ({
    length,
    efficiency,
    plies: Object.entries(plies).map(([colour, count]) => ({ colour, plies: count }))
  });
  const report = {
    end_loss: 40 * 5,
    plies: 5,
    colours: [
      { colour: 'Beyaz', plies: 3, cloth: 2 * 4040 + 5040 },
      { colour: 'Mavi', plies: 2, cloth: 2 * 4040 }
    ],
    lays: [lay(4000, 80, { Beyaz: 2, Mavi: 2 }), lay(5000, 90, { Beyaz: 1 })]
  } as unknown as ReportView;
  const [white, blue] = sharesOf(report);
  expect(white).toMatchObject({ pieces: 6400 + 4500, ends: 120 });
  expect(white?.gaps).toBeCloseTo(1600 + 500);
  expect(blue?.gaps).toBeCloseTo(1600);
});

test('an axis ends behind the largest value', () => {
  expect(axisOf(341)).toEqual([0, 50, 100, 150, 200, 250, 300, 350]);
  expect(axisOf(4.4)).toEqual([0, 1, 2, 3, 4, 5]);
  expect(axisOf(0)).toEqual([0, 1]);
});

test('the sizes of a pattern are joined', () => {
  const piece = (name: string, size: string | null, count: number, area: number) => ({
    piece: 0,
    name,
    size,
    count,
    area
  });
  const report = {
    pieces: [piece('KOL', 'S', 10, 100), piece('KOL', 'M', 20, 200), piece('CEP', null, 5, 10)]
  } as unknown as ReportView;
  expect(pieceCounts(report)).toEqual([
    { name: 'KOL', bySize: { S: 10, M: 20 }, count: 30, area: 5000 },
    { name: 'CEP', bySize: { '': 5 }, count: 5, area: 50 }
  ]);
});
