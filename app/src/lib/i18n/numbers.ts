/**
 * Reads a number that a person typed. Comma and point are both decimal signs;
 * anything else, also two of them, is not a number.
 */
export function parseNumber(text: string): number | null {
  const compact = text.replace(/[\s\u00a0\u202f]/g, '').replace('\u2212', '-');
  if (!/^-?(\d+([.,]\d*)?|[.,]\d+)$/.test(compact)) return null;
  return Number(compact.replace(',', '.'));
}

/** Reads a whole number of things. */
export function parseCount(text: string): number | null {
  const compact = text.replace(/\s/g, '');
  return /^\d{1,9}$/.test(compact) ? Number(compact) : null;
}
