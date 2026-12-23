/** How a size looks. The letter comes first, then the line, then the colour. */
export interface Ink {
  readonly line: string;
  readonly fill: string;
  /** Lengths of dashes and gaps, for a line that is three pixels wide. */
  readonly dash: readonly number[];
}

const NEUTRAL: Ink = { line: '#15233B', fill: '#CDD6DF', dash: [] };

const KNOWN: Readonly<Record<string, Ink>> = {
  XXS: { line: '#4A4A00', fill: '#E6E6B4', dash: [2, 4] },
  XS: { line: '#004F66', fill: '#BDE1EC', dash: [6, 4] },
  S: { line: '#00534A', fill: '#BFE3DB', dash: [3, 6] },
  M: { line: '#123F96', fill: '#C3D6F8', dash: [] },
  L: { line: '#15233B', fill: '#CDD6DF', dash: [13, 6] },
  XL: { line: '#6B1160', fill: '#EDC9E8', dash: [18, 5, 4, 5] },
  XXL: { line: '#6B3400', fill: '#F6D7AC', dash: [9, 5] },
  '3XL': { line: '#3A2A8C', fill: '#D7D1F6', dash: [18, 5, 4, 5, 4, 5] },
  '4XL': { line: '#4F4334', fill: '#E3DACE', dash: [24, 6] }
};

const ALIASES: Readonly<Record<string, string>> = {
  '2XS': 'XXS',
  '2XL': 'XXL',
  XXXL: '3XL',
  XXXXL: '4XL'
};

/** For sizes that are numbers or free names, in this order. */
const PALETTE = ['S', 'M', 'L', 'XL', 'XXL', 'XS', '3XL', 'XXS', '4XL'];

function known(size: string): Ink | undefined {
  const name = size.trim().toUpperCase();
  return KNOWN[ALIASES[name] ?? name];
}

/** The ink of a size within the sizes of its order. */
export function inkOf(size: string | null, sizes: readonly string[]): Ink {
  if (!size) return NEUTRAL;
  if (sizes.every((entry) => known(entry) !== undefined)) return known(size) ?? NEUTRAL;
  const index = sizes.indexOf(size);
  if (index < 0) return NEUTRAL;
  return KNOWN[PALETTE[index % PALETTE.length] ?? ''] ?? NEUTRAL;
}

/** The size that stands for the others in a table: M, or the one in the middle. */
export function baseSize(sizes: readonly string[]): string | null {
  const medium = sizes.find((size) => size.trim().toUpperCase() === 'M');
  return medium ?? sizes[Math.floor((sizes.length - 1) / 2)] ?? null;
}
