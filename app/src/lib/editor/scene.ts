import type { Cloth } from '#lib/bindings/Cloth.js';
import type { FlawArea } from '#lib/bindings/FlawArea.js';
import type { MarkerPiece } from '#lib/bindings/MarkerPiece.js';
import type { MarkerShapes } from '#lib/bindings/MarkerShapes.js';
import type { PlacementView } from '#lib/bindings/PlacementView.js';
import type { ViolationView } from '#lib/bindings/ViolationView.js';
import {
  boundsOf,
  contains,
  matrixOf,
  overlaps,
  roomiestSpot,
  undo,
  type Box,
  type Matrix,
  type Point,
  type Pose,
  type Spot
} from '#lib/model/geometry.js';
import { inkOf, type Ink } from '#lib/model/sizes.js';

/** Pieces that are narrower than this are drawn solid, in millimetres. */
const NARROW = 160;

/** A piece with everything that is needed to draw it quickly. */
export interface Shape {
  readonly piece: MarkerPiece;
  readonly outline: readonly Point[];
  readonly cut: Path2D;
  readonly inner: Path2D;
  readonly spot: Spot;
  readonly narrow: boolean;
  readonly ink: Ink;
}

/** A piece that lies on the cloth. */
export interface Item {
  readonly index: number;
  readonly shape: Shape;
  readonly pose: Pose;
  readonly matrix: Matrix;
  readonly box: Box;
  readonly locked: boolean;
}

/** Everything on one marker. */
export interface Scene {
  readonly items: readonly Item[];
  readonly length: number;
  readonly width: number;
  readonly violated: ReadonlySet<number>;
  readonly flaws: readonly FlawArea[];
  readonly repeatX: number | null;
  readonly repeatY: number | null;
}

function trace(path: Path2D, points: readonly Point[], closed: boolean): void {
  points.forEach(([x, y], i) => {
    if (i === 0) path.moveTo(x, y);
    else path.lineTo(x, y);
  });
  if (closed) path.closePath();
}

function shapeOf(piece: MarkerPiece, sizes: readonly string[]): Shape {
  const { outline, lines, notches, holes } = piece.shape;
  const cut = new Path2D();
  trace(cut, outline, true);
  const inner = new Path2D();
  for (const line of lines) trace(inner, line.points, line.closed);
  for (const notch of notches) trace(inner, notch, false);
  for (const [x, y] of holes) {
    inner.moveTo(x + 4, y);
    inner.arc(x, y, 4, 0, 2 * Math.PI);
  }
  const spot = roomiestSpot(outline);
  const ink = inkOf(piece.size, sizes);
  return { piece, outline, cut, inner, spot, narrow: spot.radius * 2 < NARROW, ink };
}

/** The shapes of a marker by the number of their piece. */
export type Shapes = ReadonlyMap<number, Shape>;

export function prepareShapes(shapes: MarkerShapes, sizes: readonly string[]): Shapes {
  return new Map(shapes.pieces.map((piece) => [piece.piece, shapeOf(piece, sizes)]));
}

export function itemAt(index: number, shape: Shape, pose: Pose, locked: boolean): Item {
  const matrix = matrixOf(pose);
  return { index, shape, pose, matrix, box: boundsOf(shape.outline, matrix), locked };
}

function keep(now: ReadonlySet<number>, last?: ReadonlySet<number>): ReadonlySet<number> {
  const same = last?.size === now.size && [...now].every((index) => last.has(index));
  return last && same ? last : now;
}

/** The pieces that break a rule. Returns `last` if nothing changed. */
export function violatedIn(
  violations: readonly ViolationView[],
  last?: ReadonlySet<number>
): ReadonlySet<number> {
  return keep(new Set(violations.flatMap((violation) => violation.placements)), last);
}

/** The pieces that are only wrong because of the chosen one, or `last` if they are the same. */
export function partnersOf(
  violations: readonly ViolationView[],
  chosen: number | null,
  last?: ReadonlySet<number>
): ReadonlySet<number> {
  const own = violations.filter(({ placements }) => placements.includes(chosen ?? -1));
  const elsewhere = violatedIn(violations.filter((violation) => !own.includes(violation)));
  const partners = [...violatedIn(own)].filter((i) => i !== chosen && !elsewhere.has(i));
  return keep(new Set(partners), last);
}

export interface MarkerState {
  readonly placements: readonly PlacementView[];
  readonly violations: readonly ViolationView[];
  readonly length: number;
  readonly width: number;
}

export function sceneOf(marker: MarkerState, shapes: Shapes, cloth: Cloth): Scene {
  const items = marker.placements.flatMap((placement, index) => {
    const shape = shapes.get(placement.piece);
    return shape ? [itemAt(index, shape, placement, placement.locked)] : [];
  });
  return {
    items,
    length: marker.length,
    width: marker.width,
    violated: violatedIn(marker.violations),
    flaws: cloth.flaws,
    repeatX: cloth.repeat_x,
    repeatY: cloth.repeat_y
  };
}

/** The pieces that can be seen in a part of the cloth. */
export function itemsIn(scene: Scene, view: Box): Item[] {
  return scene.items.filter((item) => overlaps(item.box, view));
}

/** The top piece under a point. */
export function hit(scene: Scene, point: Point): Item | null {
  const [x, y] = point;
  for (let i = scene.items.length - 1; i >= 0; i--) {
    const item = scene.items[i];
    if (!item) continue;
    const { box } = item;
    if (x < box.left || x > box.right || y < box.low || y > box.high) continue;
    if (contains(item.shape.outline, undo(item.matrix, point))) return item;
  }
  return null;
}
