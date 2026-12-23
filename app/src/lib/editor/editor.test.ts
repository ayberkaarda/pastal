import { expect, test } from 'vitest';
import type { Edit } from '#lib/bindings/Edit.js';
import type { ViolationView } from '#lib/bindings/ViolationView.js';
import { clamp, pan, readable, reveal, toCloth, toScreen, visible, whole, zoomAt, type Frame } from './camera';
import { EditQueue } from './edits';
import { Latest } from './latest';
import { ticks } from './ruler';
import { partnersOf, violatedIn } from './scene';

const FRAME: Frame = { width: 1376, height: 440, length: 5000, across: 1460 };

test('screen and cloth are each other’s reverse', () => {
  const camera = readable(FRAME);
  const [x, y] = toCloth(camera, toScreen(camera, [1234, 567]));
  expect(x).toBeCloseTo(1234);
  expect(y).toBeCloseTo(567);
});

test('the place under the pointer stays when zooming', () => {
  const camera = readable(FRAME);
  const at = [700, 200] as const;
  const before = toCloth(camera, at);
  const after = toCloth(zoomAt(camera, FRAME, 2, at), at);
  expect(after[0]).toBeCloseTo(before[0]);
  expect(after[1]).toBeCloseTo(before[1]);
});

test('the cloth cannot be scrolled away', () => {
  const close = zoomAt(readable(FRAME), FRAME, 3, [0, 36]);
  expect(pan(close, FRAME, 1e6, 1e6).left).toBe(0);
  const end = pan(close, FRAME, -1e6, -1e6);
  expect(visible(end, FRAME).right).toBeCloseTo(FRAME.length);
  expect(clamp({ ...close, scale: 1e-9 }, FRAME).scale).toBeCloseTo(whole(FRAME).scale);
});

test('a very long marker starts at a readable size', () => {
  const long = { ...FRAME, length: 45_000 };
  expect(readable(long).scale * long.across).toBeCloseTo(250);
  expect(whole(long).scale * long.length).toBeCloseTo(long.width);
});

test('a piece outside of the view is scrolled into it, others are not moved', () => {
  const camera = zoomAt(readable(FRAME), FRAME, 3, [0, 36]);
  const box = { left: 4000, right: 4400, low: 100, high: 300 };
  const view = visible(reveal(camera, FRAME, box), FRAME);
  expect(view.left).toBeLessThan(4000);
  expect(view.right).toBeGreaterThan(4400);
  expect(reveal(camera, FRAME, { left: 10, right: 20, low: 1400, high: 1410 })).toBe(camera);
});

test('the ruler has labels in whole centimetres that do not touch', () => {
  for (const scale of [0.02, 0.1, 0.27, 1, 4]) {
    const marks = ticks(0, 5000, scale);
    const labels = marks.filter(({ label }) => label !== null);
    expect(marks[0]).toEqual({ at: 0, label: 0 });
    expect(((labels[1]?.at ?? Infinity) - 0) * scale).toBeGreaterThanOrEqual(64);
  }
});

function gate(): { promise: Promise<void>; open: () => void } {
  let open = (): void => undefined;
  const promise = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { promise, open };
}

test('only the latest of several waiting values is sent', async () => {
  const first = gate();
  const sent: number[] = [];
  const latest = new Latest<number>((value) => {
    sent.push(value);
    return value === 1 ? first.promise : Promise.resolve();
  });
  for (const value of [1, 2, 3, 4]) latest.push(value);
  expect(sent).toEqual([1]);
  first.open();
  await expect.poll(() => sent).toEqual([1, 4]);
});

test('small steps that wait are added up, other edits keep their order', async () => {
  const first = gate();
  const sent: Edit[] = [];
  const queue = new EditQueue((edit) => {
    sent.push(edit);
    return sent.length === 1 ? first.promise : Promise.resolve();
  });
  const step: Edit = { kind: 'nudge', placement: 1, dx: 1, dy: 0 };
  for (let i = 0; i < 5; i++) queue.push(step);
  queue.push({ kind: 'undo' });
  queue.push(step);
  first.open();
  await expect.poll(() => sent).toEqual([step, { ...step, dx: 4 }, { kind: 'undo' }, step]);
});

test('neighbours of the chosen piece are told apart from pieces that are wrong themselves', () => {
  const violation = (...placements: number[]) => ({ placements }) as ViolationView;
  const all = [violation(1), violation(1, 2), violation(1, 3), violation(3, 4)];
  expect([...partnersOf(all, 1)]).toEqual([2]);
  expect([...partnersOf(all, null)]).toEqual([]);
  const partners = partnersOf(all, 1);
  expect(partnersOf([...all], 1, partners)).toBe(partners);
  const known = violatedIn(all);
  expect(violatedIn([...all], known)).toBe(known);
});
