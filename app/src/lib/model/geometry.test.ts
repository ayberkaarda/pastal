import { expect, test } from 'vitest';
import {
  angleBetween,
  apply,
  boundsOf,
  contains,
  edgeAt,
  matrixOf,
  nearestDirection,
  nextDirection,
  roomiestSpot,
  undo,
  type Point
} from './geometry';
import { alongAngle, angleThrough, lineAngle } from './grain';

const L: Point[] = [[0, 0], [100, 0], [100, 40], [40, 40], [40, 100], [0, 100]];

test('a pose mirrors at the x axis, turns counterclockwise and moves', () => {
  const m = matrixOf({ x: 10, y: 20, degrees: 90, mirrored: true });
  const [x, y] = apply(m, [3, 1]);
  expect(x).toBeCloseTo(11);
  expect(y).toBeCloseTo(23);
  const [backX, backY] = undo(m, [x, y]);
  expect(backX).toBeCloseTo(3);
  expect(backY).toBeCloseTo(1);
});

test('bounds and hits respect the outline', () => {
  expect(boundsOf(L)).toEqual({ left: 0, right: 100, low: 0, high: 100 });
  expect(contains(L, [20, 80])).toBe(true);
  expect(contains(L, [80, 80])).toBe(false);
});

test('the name of a piece stands inside of it', () => {
  const spot = roomiestSpot(L);
  expect(contains(L, [spot.x, spot.y])).toBe(true);
  expect(spot.radius).toBeGreaterThan(19);
});

test('the closest edge gives the direction of a gap', () => {
  expect(edgeAt(L, [101, 20])).toEqual([0, 1]);
  expect(edgeAt(L, [50, -1])).toEqual([1, 0]);
});

test('directions wrap around the circle', () => {
  expect(angleBetween(359, 1)).toBeCloseTo(2);
  expect(nearestDirection([0, 180], -5)).toBe(0);
  expect(nearestDirection([0, 180], 178)).toBe(180);
  expect(nextDirection([0, 180], 359)).toBe(180);
  expect(nextDirection([0, 90, 180, 270], 271)).toBe(0);
});

test('a grain line has no direction', () => {
  expect(lineAngle(180)).toBe(0);
  expect(lineAngle(-90)).toBe(90);
  expect(angleThrough([0, 0], [100, 100])).toBe(45);
  expect(angleThrough([100, 100], [0, 0])).toBe(45);
  expect(angleThrough([0, 0], [1, 1])).toBeNull();
  expect(alongAngle({ left: 0, right: 10, low: 0, high: 30 })).toBe(90);
});
