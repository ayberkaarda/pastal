import type { OrderView } from '#lib/bindings/OrderView.js';
import type { ShapeView } from '#lib/bindings/ShapeView.js';
import type { UnitChoiceView } from '#lib/bindings/UnitChoiceView.js';
import type { UnitName } from '#lib/bindings/UnitName.js';
import type { Point } from '#lib/model/geometry.js';

const MILLIMETRES: Readonly<Record<UnitName, number>> = {
  millimetre: 1,
  centimetre: 10,
  inch: 25.4
};

export interface UnitChoices {
  readonly choices: readonly UnitChoiceView[];
  readonly chosen: UnitName | null;
  readonly block: string;
  /** The outline of the piece, if it is known already. */
  readonly outline: readonly Point[] | null;
}

/** The size of the largest piece of an open order in every unit. */
export function choicesOf(
  order: Pick<OrderView, 'pieces'>,
  drawings: readonly ShapeView[],
  chosen: UnitName
): UnitChoices {
  let largest = 0;
  order.pieces.forEach((piece, index) => {
    const best = order.pieces[largest];
    if (best && piece.length * piece.width > best.length * best.width) largest = index;
  });
  const piece = order.pieces[largest];
  const units: readonly UnitName[] = ['millimetre', 'centimetre', 'inch'];
  return {
    choices: units.map((unit) => {
      const factor = MILLIMETRES[unit] / MILLIMETRES[chosen];
      return { unit, length: (piece?.length ?? 0) * factor, width: (piece?.width ?? 0) * factor };
    }),
    chosen,
    block: piece ? [piece.name, ...(piece.size === null ? [] : [piece.size])].join(', ') : '',
    outline: drawings[largest]?.outline ?? null
  };
}
