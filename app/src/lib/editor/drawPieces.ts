import { apply } from '#lib/model/geometry.js';
import { toScreen } from './camera';
import { drawName } from './drawName';
import { settled, type Look } from './look';
import { COLOURS, toPiece, toPixels, type Pen } from './pen';
import type { Item } from './scene';

let hatch: CanvasPattern | null = null;

function hatching(context: CanvasRenderingContext2D): CanvasPattern | string {
  if (hatch) return hatch;
  const tile = document.createElement('canvas');
  const size = 16;
  tile.width = size;
  tile.height = size;
  const pen = tile.getContext('2d');
  if (!pen) return '#FFE4E0';
  pen.fillStyle = '#FFE4E0';
  pen.fillRect(0, 0, size, size);
  pen.strokeStyle = '#EE8F86';
  pen.lineWidth = 4;
  pen.beginPath();
  for (const shift of [-size, 0, size]) {
    pen.moveTo(shift - 2, size + 2);
    pen.lineTo(shift + size + 2, -2);
  }
  pen.stroke();
  hatch = context.createPattern(tile, 'repeat');
  return hatch ?? '#FFE4E0';
}

function strokeWidth(scale: number): number {
  return Math.min(3, Math.max(1.2, scale * 11));
}

/** Draws a piece without its name. */
export function drawPiece(pen: Pen, item: Item, given: Look): void {
  const look = settled(given);
  const { context, camera } = pen;
  const { shape } = item;
  const { ink } = shape;
  const pixel = 1 / camera.scale;
  toPiece(pen, item.matrix);
  if (look.violated) {
    context.save();
    context.clip(shape.cut);
    toPixels(pen);
    context.fillStyle = hatching(context);
    const [x, y] = toScreen(camera, [item.box.left, item.box.high]);
    const { box } = item;
    context.fillRect(x, y, (box.right - box.left) * camera.scale, (box.high - box.low) * camera.scale);
    context.restore();
  } else {
    const through = look.patterned && !shape.narrow && !look.selected;
    context.globalAlpha = through ? 0.62 : 1;
    context.fillStyle = look.selected ? COLOURS.marker : shape.narrow ? ink.line : ink.fill;
    context.fill(shape.cut);
    context.globalAlpha = 1;
  }
  const small = camera.scale < 0.11;
  if (!shape.narrow && !small) {
    context.lineWidth = 1.2 * pixel;
    context.strokeStyle = look.violated ? COLOURS.violation : ink.line;
    context.stroke(shape.inner);
  }
  if (shape.narrow && !look.violated && !look.selected && !look.partner) return;
  const width = look.violated ? 6 : look.partner ? 4 : look.selected ? 5 : strokeWidth(camera.scale);
  context.lineWidth = (small ? Math.min(width, 3) : width) * pixel;
  context.lineJoin = 'round';
  const red = look.violated || look.partner;
  context.strokeStyle = red ? COLOURS.violation : look.selected ? COLOURS.ink : ink.line;
  const dashed = !small && !red && !look.selected && ink.dash.length > 0;
  if (dashed) context.setLineDash(ink.dash.map((length) => length * pixel));
  context.stroke(shape.cut);
  if (dashed) context.setLineDash([]);
}

/** The place where a piece meets the pattern of the cloth. */
export function drawReference(pen: Pen, item: Item): void {
  const { reference } = item.shape.piece;
  if (!reference || pen.camera.scale < 0.15) return;
  const { context } = pen;
  const [x, y] = toScreen(pen.camera, apply(item.matrix, reference));
  context.beginPath();
  context.arc(x, y, 9, 0, 2 * Math.PI);
  context.fillStyle = '#FFFFFF';
  context.fill();
  context.moveTo(x - 13, y);
  context.lineTo(x + 13, y);
  context.moveTo(x, y - 13);
  context.lineTo(x, y + 13);
  context.strokeStyle = COLOURS.ink;
  context.lineWidth = 2.4;
  context.stroke();
}

/** The sign of a violation, so that it does not depend on the colour. */
export function drawWarning(pen: Pen, item: Item): void {
  const { context, camera } = pen;
  const { spot } = item.shape;
  const [x, y] = toScreen(camera, apply(item.matrix, [spot.x, spot.y]));
  const room = spot.radius * 2 * camera.scale;
  const size = Math.min(1, Math.max(0.5, room / 90));
  const left = Math.max(22, x - room * 0.42 - 14 * size);
  context.save();
  context.translate(left, y + room * 0.32);
  context.scale(size, size);
  context.beginPath();
  context.moveTo(0, -20);
  context.lineTo(21, 16);
  context.lineTo(-21, 16);
  context.closePath();
  context.fillStyle = COLOURS.violation;
  context.strokeStyle = '#FFFFFF';
  context.lineWidth = 3;
  context.lineJoin = 'round';
  context.fill();
  context.stroke();
  context.beginPath();
  context.moveTo(0, -8);
  context.lineTo(0, 5);
  context.moveTo(0, 9);
  context.lineTo(0, 11.5);
  context.lineWidth = 4;
  context.stroke();
  context.restore();
}

/** Everything about these pieces, names last so that no line crosses them. */
export function drawItems(
  pen: Pen,
  items: readonly Item[],
  lookOf: (item: Item) => Look
): void {
  for (const item of items) drawPiece(pen, item, lookOf(item));
  toPixels(pen);
  for (const item of items) {
    const look = lookOf(item);
    drawName(pen, item, look);
    if (look.patterned) drawReference(pen, item);
    if (look.violated && !look.partner) drawWarning(pen, item);
  }
}
