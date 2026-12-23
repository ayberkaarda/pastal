import type { PageImage } from '#lib/bindings/PageImage.js';

/** Turns a picture of a command into something that a canvas can draw. */
export function decodePicture({ png }: PageImage): Promise<ImageBitmap> {
  const text = atob(png);
  const bytes = Uint8Array.from(text, (letter) => letter.charCodeAt(0));
  return createImageBitmap(new Blob([bytes], { type: 'image/png' }));
}
