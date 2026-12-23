import { apply, type Point } from '#lib/model/geometry.js';
import { toScreen } from './camera';
import { settled, type Look } from './look';
import { COLOURS, CONDENSED, type Pen } from './pen';
import type { Item } from './scene';

const widths = new Map<string, number>();

/** The width of a name in the condensed font at one pixel. */
function nameWidth(context: CanvasRenderingContext2D, text: string): number {
  let width = widths.get(text);
  if (width === undefined) {
    const { font } = context;
    context.font = `800 100px ${CONDENSED}`;
    width = context.measureText(text).width / 100;
    context.font = font;
    widths.set(text, width);
  }
  return width;
}

function lock(context: CanvasRenderingContext2D, x: number, y: number, size: number): void {
  const unit = size / 24;
  context.lineWidth = Math.max(1.5, 2.6 * unit);
  context.strokeRect(x + 5 * unit, y + 11 * unit, 14 * unit, 10 * unit);
  context.beginPath();
  context.moveTo(x + 8 * unit, y + 11 * unit);
  context.lineTo(x + 8 * unit, y + 7 * unit);
  context.arc(x + 12 * unit, y + 7 * unit, 4 * unit, Math.PI, 0);
  context.lineTo(x + 16 * unit, y + 11 * unit);
  context.stroke();
}

function arrow(context: CanvasRenderingContext2D, item: Item, x: number, y: number, half: number): void {
  // The piece is drawn with its grain along x, so the arrow turns with it.
  const { a, b } = item.matrix;
  const [dx, dy] = [a, -b];
  const point = (along: number, across: number): Point => [
    x + dx * along - dy * across,
    y + dy * along + dx * across
  ];
  context.beginPath();
  const line = (from: Point, to: Point): void => {
    context.moveTo(...from);
    context.lineTo(...to);
  };
  line(point(-half, 0), point(half, 0));
  for (const end of [-1, 1]) {
    line(point(end * half, 0), point(end * (half - 8), 4));
    line(point(end * half, 0), point(end * (half - 8), -4));
  }
  context.lineWidth = 2.2;
  context.stroke();
}

/** The height of capitals in this font, as a part of the font size. */
const CAPITAL = 0.7;
/** Pixels that the arrow head is high. */
const ARROW = 8;

/** The size, the name, the direction of the grain and the lock of a piece. */
export function drawName(pen: Pen, item: Item, given: Look): void {
  const look = settled(given);
  const { context, camera } = pen;
  const { shape, locked } = item;
  const room = shape.spot.radius * 2 * camera.scale;
  if (room < 11) return;
  const [x, y] = toScreen(camera, apply(item.matrix, [shape.spot.x, shape.spot.y]));
  const { name, size } = shape.piece;
  const plain = look.violated || look.selected;
  context.fillStyle = look.violated
    ? COLOURS.violation
    : look.selected
      ? COLOURS.ink
      : shape.narrow
        ? '#FFFFFF'
        : shape.ink.line;
  context.strokeStyle = context.fillStyle;
  context.textAlign = 'center';
  context.textBaseline = 'alphabetic';
  const letter = size ?? name;
  if (shape.narrow || room < 62) {
    const height = Math.min(30, room * 0.92, (room * 1.7) / nameWidth(context, letter));
    if (height < 9) return;
    context.font = `800 ${height}px ${CONDENSED}`;
    if (look.violated) plate(context, x, y, nameWidth(context, letter) * height, height);
    context.fillText(letter, x, y + height * 0.35);
    if (locked) lock(context, x + (nameWidth(context, letter) * height) / 2 + 2, y - height / 2, height);
    return;
  }
  // Name, letter and arrow form one stack that stays within the piece.
  const height = Math.min(40, room * 0.34, (room * 0.9) / nameWidth(context, letter));
  const caption = Math.min(17, room * 0.2, (room * 0.9) / nameWidth(context, name));
  const named = size !== null && caption >= 11.5;
  const gap = Math.min(11, room * 0.1);
  const stack = (named ? caption * CAPITAL + gap : 0) + height * CAPITAL + gap + ARROW;
  let base = y - stack / 2;
  if (named) {
    base += caption * CAPITAL;
    context.font = `600 ${caption}px ${CONDENSED}`;
    context.fillText(name, x, base);
    base += gap;
  }
  base += height * CAPITAL;
  const middle = base - (height * CAPITAL) / 2;
  const width = nameWidth(context, letter) * height;
  if (look.violated || (look.patterned && !plain)) plate(context, x, middle, width, height * 0.8);
  context.font = `800 ${height}px ${CONDENSED}`;
  context.fillText(letter, x, base);
  if (locked) lock(context, x + width / 2 + 5, middle - height * 0.4, height * 0.78);
  arrow(context, item, x, base + gap + ARROW / 2, Math.min(34, room * 0.3));
}

function plate(context: CanvasRenderingContext2D, x: number, y: number, w: number, h: number): void {
  const colour = context.fillStyle;
  context.fillStyle = '#FFFFFF';
  context.beginPath();
  context.roundRect(x - w / 2 - 7, y - h * 0.5 - 3, w + 14, h + 6, 4);
  context.fill();
  context.fillStyle = colour;
}
