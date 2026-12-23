import { expect, test } from 'vitest';
import type { OrderView } from '#lib/bindings/OrderView.js';
import type { PieceView } from '#lib/bindings/PieceView.js';
import type { PlanView } from '#lib/bindings/PlanView.js';
import type { QuestionView } from '#lib/bindings/QuestionView.js';
import { decisionsOf, windowAround } from './decisions';
import { dyeOf, isDark } from './dyes';
import { groupPieces, piecesPerGarment } from './pieces';
import { strengthsOf } from './plans';
import { baseSize, inkOf } from './sizes';
import { parseCells, rowsOf } from './table';

const GRAIN: QuestionView = { number: 0, kind: 'grain', at: null, gap: null, answer: null };

function piece(name: string, size: string | null, more: Partial<PieceView> = {}): PieceView {
  return {
    name,
    size,
    material: null,
    as_drawn: 1,
    mirrored: 1,
    included: true,
    length: 600,
    width: 400,
    rules: { any_quarter_turn: false, max_tilt: 0, matched: false, accepts_flaws: false },
    open: [],
    answered: [],
    ...more
  };
}

function order(pieces: PieceView[], more: Partial<OrderView> = {}): OrderView {
  return { unit: null, layers: [], pieces, sizes: ['S', 'M', 'L'], ...more } as OrderView;
}

test('one question for all sizes of a pattern', () => {
  const answered: QuestionView = { ...GRAIN, answer: { kind: 'grain', degrees: 90 } };
  const decisions = decisionsOf(
    order(
      [
        piece('KOL', 'S', { open: [GRAIN] }),
        piece('ROBA', 'S', { open: [GRAIN] }),
        piece('KOL', 'M', { answered: [answered] }),
        piece('KOL', 'L', { open: [GRAIN] })
      ],
      { unit: 'centimetre', layers: [{ name: '42', elements: 2, decision: null }] }
    )
  );
  expect(decisions.map(({ kind, open }) => [kind, open])).toEqual([
    ['unit', false],
    ['grain', true],
    ['grain', true],
    ['grain', false],
    ['layer', true]
  ]);
  expect(decisions[1]).toMatchObject({ name: 'KOL', pieces: [0, 3], sizes: ['S', 'L'] });
});

test('a piece with two open gaps is asked about one at a time', () => {
  const gap = (number: number, width: number): QuestionView => ({
    ...GRAIN,
    number,
    kind: 'gap',
    at: [0, 0],
    gap: width
  });
  const decisions = decisionsOf(order([piece('CEP', 'M', { open: [gap(0, 0.4), gap(1, 0.9)] })]));
  expect(decisions).toHaveLength(1);
  expect(decisions[0]).toMatchObject({ gap: 0.4 });
});

test('the strip shows the entries around the current one', () => {
  expect(windowAround([1, 2, 3, 4, 5, 6], 3, 4)).toEqual([3, 4, 5, 6]);
  expect(windowAround([1, 2], 0, 4)).toEqual([1, 2]);
});

test('patterns are counted in the base size only', () => {
  const all = order([piece('KOL', 'S'), piece('KOL', 'M'), piece('ROBA', 'M', { mirrored: 0 }), piece('TELA', 'M', { included: false })]);
  expect(groupPieces(all).map(({ name, base }) => [name, base.piece.size])).toEqual([
    ['KOL', 'M'],
    ['ROBA', 'M'],
    ['TELA', 'M']
  ]);
  expect(piecesPerGarment(all)).toBe(3);
});

function plan(cloth: number, lays: number, highest: number): PlanView {
  return { cloth, highest, lays: Array.from({ length: lays }, () => ({})), garments: [], plies: 0, end_loss: 0 } as unknown as PlanView;
}

test('a plan is only praised for what it alone does best', () => {
  expect(strengthsOf([plan(755_400, 2, 90)])).toEqual(['only']);
  expect(strengthsOf([plan(755_400, 2, 90), plan(750_700, 3, 90), plan(755_400, 3, 65)])).toEqual([
    'lays',
    'cloth',
    'low'
  ]);
  expect(strengthsOf([plan(700_000, 2, 90), plan(700_000, 2, 90)])).toEqual(['between', 'between']);
});

test('sizes keep their ink, unknown ones get a stable one', () => {
  expect(inkOf('M', ['S', 'M']).line).toBe('#123F96');
  expect(inkOf('2XL', ['M', '2XL'])).toEqual(inkOf('XXL', ['XXL']));
  expect(inkOf('38', ['36', '38', '40'])).not.toEqual(inkOf('40', ['36', '38', '40']));
  expect(baseSize(['36', '38', '40'])).toBe('38');
  expect(baseSize(['S', 'M', 'L', 'XL'])).toBe('M');
});

test('colours are recognised in both languages, others are not guessed', () => {
  expect(dyeOf('AÇIK MAVİ')).toBe('#9CC7EA');
  expect(dyeOf('Navy')).toBe('#1D2F5E');
  expect(dyeOf('Renk 7')).toBeNull();
  expect(isDark('#1D2F5E')).toBe(true);
  expect(isDark('#9CC7EA')).toBe(false);
});

test('the order becomes a table and cells can be pasted', () => {
  const rows = rowsOf([
    { colour: 'Beyaz', size: 'S', quantity: 60 },
    { colour: 'Beyaz', size: 'M', quantity: 70 },
    { colour: 'Lacivert', size: 'S', quantity: 30 }
  ]);
  expect(rows.map(({ colour, cells }) => [colour, cells])).toEqual([
    ['Beyaz', { S: '60', M: '70' }],
    ['Lacivert', { S: '30' }]
  ]);
  expect(parseCells('Beyaz\t60\t70\r\nMavi\t1\t2\r\n')).toEqual([
    ['Beyaz', '60', '70'],
    ['Mavi', '1', '2']
  ]);
});
