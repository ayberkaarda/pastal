import type { Matrix } from '#lib/model/geometry.js';
import { RULER, type Camera, type Frame } from './camera';
import type { Scene } from './scene';

export const COLOURS = {
  ink: '#15233B',
  paper: '#FCFDFD',
  cloth: '#EEF3F6',
  rule: '#8296A6',
  marker: '#FFE27A',
  violation: '#B5121B'
} as const;

export const CONDENSED = '"Sofia Sans Condensed", "Arial Narrow", sans-serif';
export const SANS = '"Sofia Sans", "Segoe UI", sans-serif';

/** The fonts of the canvas, to load them before the first drawing. */
export const FONTS = [`800 20px ${CONDENSED}`, `600 20px ${CONDENSED}`, `700 17px ${SANS}`];

/** What everything on the screen is drawn with. */
export interface Pen {
  readonly context: CanvasRenderingContext2D;
  readonly camera: Camera;
  readonly frame: Frame;
  /** Device pixels per pixel. */
  readonly ratio: number;
}

/** From the millimetres of a piece to the pixels of the screen. */
export function toPiece({ context, camera, ratio }: Pen, m: Matrix): void {
  const scale = camera.scale * ratio;
  context.setTransform(
    scale * m.a,
    -scale * m.b,
    scale * m.c,
    -scale * m.d,
    scale * (m.x - camera.left),
    scale * (camera.high - m.y) + RULER * ratio
  );
}

/** Back to the pixels of the page. */
export function toPixels({ context, ratio }: Pen): void {
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
}

/** Clears a layer. */
export function clear(pen: Pen): void {
  toPixels(pen);
  pen.context.clearRect(0, 0, pen.frame.width, pen.frame.height);
}

/** Keeps the ruler readable while the cloth is scrolled below it. */
export function clearRuler(pen: Pen, scene: Scene): void {
  if (pen.camera.high >= scene.width) return;
  toPixels(pen);
  pen.context.clearRect(0, 0, pen.frame.width, RULER);
}
