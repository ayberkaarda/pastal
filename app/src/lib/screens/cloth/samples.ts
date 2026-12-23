import type { Cloth } from '#lib/bindings/Cloth.js';
import type { OrderView } from '#lib/bindings/OrderView.js';
import type { ShapeView } from '#lib/bindings/ShapeView.js';
import { boundsOf, matrixOf, type Box, type Point, type Pose } from '#lib/model/geometry.js';
import { groupPieces } from '#lib/model/pieces.js';
import { inkOf, type Ink } from '#lib/model/sizes.js';

/** A piece on the drawing of the cloth. */
export interface Sample {
  readonly key: string;
  readonly name: string;
  readonly size: string | null;
  readonly ink: Ink;
  /** As it has to be cut, enlarged by the shrinkage. */
  readonly outline: readonly Point[];
  /** As it is in the pattern file. */
  readonly original: readonly Point[];
  readonly pose: Pose;
  readonly box: Box;
}

const START = 80;
const COLUMN_GAP = 160;
const ROW_GAP = 30;
const SHOWN = 3;

function phase(value: number, repeat: number | null): number {
  return repeat === null ? value : Math.ceil(value / repeat - 1e-9) * repeat;
}

/**
 * A few pieces that show what the cloth allows: one alone, one with its mirror
 * image, and one in both directions if the cloth has no nap.
 */
export function samplesOf(order: OrderView, drawings: readonly ShapeView[], cloth: Cloth): Sample[] {
  const usable = cloth.width - 2 * cloth.selvedge;
  const long = 1 / (1 - cloth.shrinkage_length / 100);
  const wide = 1 / (1 - cloth.shrinkage_width / 100);
  const groups = groupPieces(order)
    .filter(({ base }) => base.piece.included && drawings[base.index])
    .sort((a, b) => b.base.piece.length * b.base.piece.width - a.base.piece.length * a.base.piece.width)
    .slice(0, SHOWN)
    // The one with a mirror image stands in the middle.
    .sort((a, b) => Number(a.base.piece.mirrored > 0) - Number(b.base.piece.mirrored > 0));
  const samples: Sample[] = [];
  let x = START + (cloth.nap === 'one_way' ? 1000 : 0);
  groups.forEach(({ base, name, key }, position) => {
    const shape = drawings[base.index];
    if (!shape) return;
    const original = shape.outline;
    const outline = original.map(([px, py]): Point => [px * long, py * wide]);
    const poses: Omit<Pose, 'x' | 'y'>[] = [{ degrees: 0, mirrored: false }];
    if (position === 1 && base.piece.mirrored > 0) poses.push({ degrees: 0, mirrored: true });
    if (position === 2 && cloth.nap === 'none') poses.push({ degrees: 180, mirrored: false });
    const boxes = poses.map((pose) => boundsOf(outline, matrixOf({ ...pose, x: 0, y: 0 })));
    const height = boxes.reduce((sum, box) => sum + box.high - box.low, ROW_GAP * (poses.length - 1));
    const stacked = height <= usable ? poses.length : 1;
    const middle = boundsOf(outline);
    let top = stacked === poses.length ? (usable + height) / 2 : (usable + middle.high - middle.low) / 2;
    let widest = 0;
    poses.slice(0, stacked).forEach((pose, i) => {
      const box = boxes[i];
      if (!box) return;
      const own = { x: phase(x - box.left, cloth.repeat_x), y: phase(top - box.high, cloth.repeat_y) };
      if (own.y + box.high > usable) own.y -= cloth.repeat_y ?? 0;
      const placed = { ...pose, ...own };
      samples.push({
        key: `${key} ${i}`,
        name,
        size: base.piece.size,
        ink: inkOf(base.piece.size, order.sizes),
        outline,
        original,
        pose: placed,
        box: boundsOf(outline, matrixOf(placed))
      });
      top -= box.high - box.low + ROW_GAP;
      widest = Math.max(widest, box.right - box.left);
    });
    x += widest + COLUMN_GAP;
  });
  return samples;
}
