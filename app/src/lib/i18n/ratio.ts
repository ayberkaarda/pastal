import type { SizeCount } from '#lib/bindings/SizeCount.js';
import { m } from '#lib/paraglide/messages.js';

/** The garments on a marker, as they are written in a workshop: M1 L2 XL1. */
export function ratioText(ratio: readonly SizeCount[]): string {
  return ratio
    .map(({ size, count }) => {
      if (size === '') return m.ratio_garments({ count });
      return /\d$/.test(size) ? `${size}×${count}` : `${size}${count}`;
    })
    .join(' ');
}
