import type { LayerUseName } from '#lib/bindings/LayerUseName.js';
import type { OrderView } from '#lib/bindings/OrderView.js';
import type { PieceAnswer } from '#lib/bindings/PieceAnswer.js';
import type { QuestionKind } from '#lib/bindings/QuestionKind.js';
import type { UnitName } from '#lib/bindings/UnitName.js';

export interface UnitDecision {
  readonly kind: 'unit';
  readonly key: string;
  readonly open: false;
  readonly unit: UnitName;
}

export interface LayerDecision {
  readonly kind: 'layer';
  readonly key: string;
  readonly open: boolean;
  readonly name: string;
  readonly elements: number;
  readonly use: LayerUseName | null;
}

/** The same question for one pattern in several sizes. */
export interface PieceDecision {
  readonly kind: QuestionKind;
  readonly key: string;
  readonly open: boolean;
  readonly name: string;
  readonly pieces: readonly number[];
  readonly sizes: readonly string[];
  readonly answer: PieceAnswer | null;
  /** The widest gap, in millimetres. */
  readonly gap: number | null;
}

export type Decision = UnitDecision | LayerDecision | PieceDecision;

const ORDER: readonly Decision['kind'][] = ['unit', 'grain', 'gap', 'quantity', 'layer'];

/** A question stays the same one when it is answered or opened again. */
function pieceKey(kind: QuestionKind, name: string, material: string | null): string {
  return `${kind}\n${name}\n${material ?? ''}`;
}

/** Every decision about the pattern file, made or missing, in a fixed order. */
export function decisionsOf(order: OrderView): Decision[] {
  const pieces = new Map<string, PieceDecision>();
  order.pieces.forEach((piece, index) => {
    // Only the first open question of a kind can be answered at a time.
    const first = piece.open.filter(
      (question, i) => piece.open.findIndex((other) => other.kind === question.kind) === i
    );
    for (const question of [...first, ...piece.answered]) {
      const key = pieceKey(question.kind, piece.name, piece.material);
      const id = `${key}\n${JSON.stringify(question.answer)}`;
      const known = pieces.get(id);
      const sizes = piece.size === null ? [] : [piece.size];
      if (known?.pieces.includes(index)) continue;
      pieces.set(id, {
        kind: question.kind,
        key,
        open: question.answer === null,
        name: piece.name,
        pieces: [...(known?.pieces ?? []), index],
        sizes: [...(known?.sizes ?? []), ...sizes],
        answer: question.answer,
        gap: question.gap === null ? (known?.gap ?? null) : Math.max(question.gap, known?.gap ?? 0)
      });
    }
  });
  const unit: Decision[] = order.unit
    ? [{ kind: 'unit', key: 'unit', open: false, unit: order.unit }]
    : [];
  const layers = order.layers.map(
    (layer): LayerDecision => ({
      kind: 'layer',
      key: `layer\n${layer.name}`,
      open: layer.decision === null,
      name: layer.name,
      elements: layer.elements,
      use: layer.decision
    })
  );
  const all: Decision[] = [...unit, ...pieces.values(), ...layers];
  return all.sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind));
}

/** A part of a long list around its current entry. */
export function windowAround<T>(entries: readonly T[], current: number, size: number): T[] {
  const start = Math.min(Math.max(0, current - 1), Math.max(0, entries.length - size));
  return entries.slice(start, start + size);
}
