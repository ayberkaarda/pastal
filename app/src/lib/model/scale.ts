/** The edge of the square on the first page, in millimetres. */
export const SQUARE = 100;
/** Nobody reads a ruler more exactly. */
export const TOLERANCE = 0.5;

export type ScaleResult =
  | { readonly kind: 'right' }
  | { readonly kind: 'larger' | 'smaller'; readonly percent: number }
  /** So far away that it is more likely a slip of the keyboard. */
  | { readonly kind: 'unlikely' };

/** What a measured edge says about everything else on the paper. */
export function judgeScale(measured: number): ScaleResult {
  if (measured < SQUARE / 5 || measured > SQUARE * 3) return { kind: 'unlikely' };
  const error = measured - SQUARE;
  if (Math.abs(error) <= TOLERANCE + 1e-9) return { kind: 'right' };
  return { kind: error > 0 ? 'larger' : 'smaller', percent: (Math.abs(error) / SQUARE) * 100 };
}
