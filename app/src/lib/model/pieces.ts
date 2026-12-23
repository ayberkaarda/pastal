import type { OrderView } from '#lib/bindings/OrderView.js';
import type { PieceView } from '#lib/bindings/PieceView.js';
import { baseSize } from './sizes';

export interface Member {
  /** The number of the piece in the order. */
  readonly index: number;
  readonly piece: PieceView;
}

/** One pattern in all its sizes. */
export interface PieceGroup {
  readonly key: string;
  readonly name: string;
  readonly material: string | null;
  readonly members: readonly Member[];
  /** The size that is shown in tables. */
  readonly base: Member;
}

export function groupPieces(order: Pick<OrderView, 'pieces' | 'sizes'>): PieceGroup[] {
  const groups = new Map<string, Member[]>();
  order.pieces.forEach((piece, index) => {
    const key = `${piece.name}\n${piece.material ?? ''}`;
    const members = groups.get(key);
    if (members) members.push({ index, piece });
    else groups.set(key, [{ index, piece }]);
  });
  const wanted = baseSize(order.sizes);
  return [...groups].flatMap(([key, members]) => {
    const base = members.find((member) => member.piece.size === wanted) ?? members[0];
    if (!base) return [];
    return [{ key, name: base.piece.name, material: base.piece.material, members, base }];
  });
}

/** Pieces that are cut for one garment of the base size. */
export function piecesPerGarment(order: Pick<OrderView, 'pieces' | 'sizes'>): number {
  return groupPieces(order).reduce((sum, { base: { piece } }) => {
    return piece.included ? sum + piece.as_drawn + piece.mirrored : sum;
  }, 0);
}
