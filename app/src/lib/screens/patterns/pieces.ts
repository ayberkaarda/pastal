import type { OrderView } from '#lib/bindings/OrderView.js';
import type { ShapeView } from '#lib/bindings/ShapeView.js';
import { inkOf, type Ink } from '#lib/model/sizes.js';

/** A piece in one size, ready to be drawn. */
export interface SizedShape {
  readonly index: number;
  readonly size: string | null;
  readonly shape: ShapeView;
  readonly ink: Ink;
}

export function shapesOf(
  order: OrderView,
  drawings: readonly ShapeView[],
  pieces: readonly number[]
): SizedShape[] {
  return pieces.flatMap((index) => {
    const shape = drawings[index];
    const size = order.pieces[index]?.size ?? null;
    return shape ? [{ index, size, shape, ink: inkOf(size, order.sizes) }] : [];
  });
}

/** The same pattern in the sizes that the question is not about. */
export function siblingsOf(order: OrderView, pieces: readonly number[]): number[] {
  const own = order.pieces[pieces[0] ?? -1];
  if (!own) return [];
  return order.pieces.flatMap((piece, index) => {
    const same = piece.name === own.name && piece.material === own.material;
    return same && !pieces.includes(index) ? [index] : [];
  });
}
