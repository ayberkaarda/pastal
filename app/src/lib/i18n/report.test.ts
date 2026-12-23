import { expect, test } from 'vitest';
import type { OrderView } from '#lib/bindings/OrderView.js';
import type { ReportView } from '#lib/bindings/ReportView.js';
import { reportText } from './report';

const SIZES = ['XS', 'S', 'M', 'L', 'XL', 'XXL'];

function reportWith(sizes: readonly string[]): ReportView {
  const pieces = sizes.map((size, piece) => ({ piece, name: 'KOL', size, count: 1000, area: 2e5 }));
  return {
    cloth: 1_234_560,
    end_loss: 400,
    width: 1460,
    plies: 10,
    ordered: 95,
    cut: 100,
    per_garment: 12_345.6,
    colours: [{ colour: 'Mavi', ordered: 95, cut: 100, plies: 10, cloth: 1_234_560 }],
    lays: [],
    pieces_area: 2e8 * sizes.length,
    gaps_area: 1e8,
    ends_area: 1e7,
    waste: 15.84,
    piece_count: 1000 * sizes.length,
    pieces,
    others: []
  };
}

const order = { name: 'GM-214', sizes: SIZES } as unknown as OrderView;

test('every row of the report has as many cells as its head', () => {
  for (const sizes of [SIZES.slice(0, 3), SIZES]) {
    const { tables, title } = reportText(order, reportWith(sizes));
    expect(title).toMatch(/^GM-214: 1.234[.,]6.m/);
    expect(tables).toHaveLength(3);
    for (const { head, rows } of tables) {
      expect(rows.at(-1)?.total).toBe(true);
      for (const { cells } of rows) expect(cells).toHaveLength(head.length);
    }
  }
});

test('pieces get a column per size only while the columns fit on paper', () => {
  const pieces = (sizes: readonly string[]) => reportText(order, reportWith(sizes)).tables[2];
  const few = pieces(['S', 'M']);
  expect(few?.head).toHaveLength(5);
  expect(few?.rows.map(({ cells }) => cells[0])).toHaveLength(2);
  const many = pieces(SIZES);
  expect(many?.head).toHaveLength(3);
  expect(many?.rows[0]?.cells[0]).toBe('KOL, XS');
  expect(many?.rows).toHaveLength(SIZES.length + 1);
});
