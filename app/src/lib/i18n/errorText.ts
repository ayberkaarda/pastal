import type { CommandFailure } from '#lib/api/errors.js';
import type { PieceView } from '#lib/bindings/PieceView.js';
import { m } from '#lib/paraglide/messages.js';
import { cm, limit, metres, millimetres, short } from './format';
import { lookUp } from './lookUp';

/** Limits that are lengths are shown in the unit of their field. */
const LENGTHS: Readonly<Record<string, (mm: number) => string>> = {
  width: (mm) => cm(mm, 0),
  selvedge: cm,
  repeat_x: cm,
  repeat_y: cm,
  length: cm,
  max_length: metres,
  lay_cost: metres,
  end_loss: cm,
  min_gap: millimetres,
  frame: (mm) => cm(mm, 0),
  x: cm,
  y: cm
};
const SHARES = new Set(['under', 'over', 'shrinkage_length', 'shrinkage_width']);

function amount(field: string, text: string | undefined): string {
  const value = Number(text);
  if (SHARES.has(field)) return limit(value);
  return (LENGTHS[field] ?? short)(value);
}

/** Which values are accepted, for the field that was wrong. */
export function rangeText(details: CommandFailure['details']): string {
  const field = details['field'] ?? '';
  return m.error_input_range({
    min: amount(field, details['min']),
    max: amount(field, details['max'])
  });
}

export function pieceName(piece: Pick<PieceView, 'name' | 'size'>): string {
  return piece.size === null ? piece.name : `${piece.name}, ${piece.size}`;
}

/** The text of a failed command in the language of the page. */
export function errorText(failure: CommandFailure, pieces: readonly PieceView[] = []): string {
  if (failure.code === 'input_range') return rangeText(failure.details);
  const { details } = failure;
  const piece = pieces[Number(details['piece'])];
  return (
    lookUp(`error_${failure.code}`, {
      ...details,
      ...(details['piece'] === undefined ? {} : { piece: piece ? pieceName(piece) : details['piece'] })
    }) ?? m.error_unexpected({ reason: details['reason'] ?? failure.code })
  );
}
