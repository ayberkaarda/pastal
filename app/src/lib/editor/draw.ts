import type { FlawArea } from '#lib/bindings/FlawArea.js';
import { apply, type Matrix, type Point } from '#lib/model/geometry.js';
import { FOOT, RULER, toScreen, visible, type Camera, type Frame } from './camera';
import { ticks } from './ruler';
import type { Item, Scene } from './scene';

export const COLOURS = {
  ink: '#15233B',
  paper: '#FCFDFD',
  cloth: '#EEF3F6',
  rule: '#8296A6',
  marker: '#FFE27A',
  violation: '#B5121B'
} as const;

const CONDENSED = '"Sofia Sans Condensed", "Arial Narrow", sans-serif';
const SANS = '"Sofia Sans", "Segoe UI", sans-serif';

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

export interface Look {
  readonly violated: boolean;
  /** Only wrong because of the chosen piece, which is marked instead. */
  readonly partner?: boolean;
  readonly selected: boolean;
  /** The pattern of the cloth shows through the piece. */
  readonly patterned: boolean;
}

/** A partner of a violation keeps its colours and only gets a red line. */
function settled(look: Look): Look {
  return look.partner ? { ...look, violated: false } : look;
}

/** From the millimetres of a piece to the pixels of the screen. */
function toPiece({ context, camera, ratio }: Pen, m: Matrix): void {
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

function toPixels({ context, ratio }: Pen): void {
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
}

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
  const full = Math.min(1, room / 118);
  const height = Math.min(42, 40 * full, (room * 0.9) / nameWidth(context, letter));
  const chip = look.violated || (look.patterned && !plain);
  if (chip) plate(context, x, y, nameWidth(context, letter) * height, height);
  context.font = `800 ${height}px ${CONDENSED}`;
  context.fillText(letter, x, y + height * 0.35);
  if (locked) {
    lock(context, x + (nameWidth(context, letter) * height) / 2 + 5, y - height * 0.42, height * 0.78);
  }
  const caption = Math.min(17, (room * 0.92) / nameWidth(context, name));
  if (size !== null && caption >= 12) {
    context.font = `600 ${caption}px ${CONDENSED}`;
    context.fillText(name, x, y - height * 0.35 - 9);
  }
  arrow(context, item, x, y + height * 0.35 + 14, Math.min(34, room * 0.3));
}

function plate(context: CanvasRenderingContext2D, x: number, y: number, w: number, h: number): void {
  const colour = context.fillStyle;
  context.fillStyle = '#FFFFFF';
  context.beginPath();
  context.roundRect(x - w / 2 - 7, y - h * 0.5 - 3, w + 14, h + 6, 4);
  context.fill();
  context.fillStyle = colour;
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

function drawRepeat(pen: Pen, scene: Scene): void {
  const { context, camera, frame } = pen;
  const view = visible(camera, frame);
  const [right, low] = [Math.min(view.right, frame.length), Math.max(0, view.low)];
  const [x0, y0] = toScreen(camera, [Math.max(0, view.left), Math.min(view.high, scene.width)]);
  const [x1, y1] = toScreen(camera, [right, low]);
  const bands = (repeat: number, from: number, to: number, bar: Bar): void => {
    const size = repeat * camera.scale;
    if (size < 3) return;
    for (let i = Math.floor(from / repeat); i <= Math.ceil(to / repeat); i++) {
      const at = i * repeat;
      bar(at, size * 0.36, 'rgb(62 122 102 / 34%)');
      if (size < 9) continue;
      bar(at + repeat * 0.42, Math.max(1, size * 0.035), 'rgb(176 122 30 / 75%)');
      bar(at, Math.max(1, size * 0.03), 'rgb(18 53 43 / 90%)');
    }
  };
  context.save();
  context.beginPath();
  context.rect(x0, y0, x1 - x0, y1 - y0);
  context.clip();
  context.fillStyle = '#F1F3EC';
  context.fillRect(x0, y0, x1 - x0, y1 - y0);
  if (scene.repeatX !== null) {
    bands(scene.repeatX, Math.max(0, view.left), right, (at, width, colour) => {
      context.fillStyle = colour;
      context.fillRect(toScreen(camera, [at, 0])[0] - width / 2, y0, width, y1 - y0);
    });
  }
  if (scene.repeatY !== null) {
    bands(scene.repeatY, low, Math.min(view.high, scene.width), (at, width, colour) => {
      context.fillStyle = colour;
      context.fillRect(x0, toScreen(camera, [0, at])[1] - width / 2, x1 - x0, width);
    });
  }
  context.restore();
}

type Bar = (at: number, width: number, colour: string) => void;

/** The cloth below the pieces. */
export function drawCloth(pen: Pen, scene: Scene): void {
  const { context, camera, frame } = pen;
  toPixels(pen);
  context.clearRect(0, 0, frame.width, frame.height);
  const [x0, y0] = toScreen(camera, [0, scene.width]);
  const [x1, y1] = toScreen(camera, [frame.length, 0]);
  context.fillStyle = COLOURS.cloth;
  context.fillRect(x0, y0, x1 - x0, y1 - y0);
  if (scene.repeatX !== null || scene.repeatY !== null) drawRepeat(pen, scene);
}

function drawFlaw(pen: Pen, flaw: FlawArea, index: number): void {
  const { context, camera } = pen;
  const [x0, y0] = toScreen(camera, [flaw.x, flaw.y + flaw.width]);
  const [x1, y1] = toScreen(camera, [flaw.x + flaw.length, flaw.y]);
  const [w, h] = [Math.max(6, x1 - x0), Math.max(6, y1 - y0)];
  context.fillStyle = COLOURS.marker;
  context.strokeStyle = COLOURS.ink;
  context.lineWidth = 2;
  context.fillRect(x0, y0, w, h);
  context.strokeRect(x0, y0, w, h);
  context.beginPath();
  context.moveTo(x0, y0);
  context.lineTo(x0 + w, y0 + h);
  context.moveTo(x0 + w, y0);
  context.lineTo(x0, y0 + h);
  context.stroke();
  const [cx, cy] = [x0 + w + 18, y0 + h / 2];
  context.beginPath();
  context.arc(cx, cy, 13, 0, 2 * Math.PI);
  context.fill();
  context.stroke();
  context.fillStyle = COLOURS.ink;
  context.font = `800 17px ${CONDENSED}`;
  context.textAlign = 'center';
  context.fillText(String(index + 1), cx, cy + 6);
}

/** What lies on top of the pieces: flaws, the ruler and the end of the marker. */
export function drawFrame(pen: Pen, scene: Scene, length: number): void {
  const { context, camera, frame } = pen;
  toPixels(pen);
  scene.flaws.forEach((flaw, index) => {
    if (flaw.x < length) drawFlaw(pen, flaw, index);
  });
  const view = visible(camera, frame);
  context.strokeStyle = COLOURS.ink;
  context.fillStyle = COLOURS.ink;
  context.lineWidth = 2;
  context.font = `700 17px ${SANS}`;
  context.textBaseline = 'alphabetic';
  context.beginPath();
  const end = Math.min(view.right, frame.length);
  for (const { at, label } of ticks(view.left, end, camera.scale)) {
    const x = toScreen(camera, [at, 0])[0];
    context.moveTo(x, RULER - 3);
    context.lineTo(x, label === null ? RULER - 9 : RULER - 16);
    if (label === null) continue;
    const width = context.measureText(String(label)).width;
    context.textAlign = 'left';
    context.fillText(String(label), Math.min(frame.width - width, Math.max(0, x - width / 2)), 16);
  }
  context.stroke();
  const top = Math.max(RULER, toScreen(camera, [0, scene.width])[1]);
  const bottom = Math.min(frame.height - 2, toScreen(camera, [0, 0])[1]);
  const right = toScreen(camera, [end, 0])[0];
  context.lineWidth = 3;
  context.beginPath();
  context.moveTo(0, top);
  context.lineTo(right, top);
  context.moveTo(0, bottom);
  context.lineTo(right, bottom);
  context.stroke();
  const x = toScreen(camera, [length, 0])[0];
  if (x <= frame.width + 3) {
    context.lineWidth = 5;
    context.beginPath();
    context.moveTo(Math.min(x, frame.width - 2.5), 6);
    context.lineTo(Math.min(x, frame.width - 2.5), bottom + FOOT / 2);
    context.stroke();
  }
}

/** The cloth that a search has saved so far. */
export function drawSaving(pen: Pen, from: number, to: number, width: number, text: string): void {
  const { context, camera } = pen;
  toPixels(pen);
  const [x0, y0] = toScreen(camera, [from, width]);
  const [x1, y1] = toScreen(camera, [to, 0]);
  if (x1 - x0 < 2) return;
  context.fillStyle = COLOURS.marker;
  context.fillRect(x0, y0, x1 - x0, y1 - y0);
  context.strokeStyle = COLOURS.ink;
  context.lineWidth = 3;
  context.setLineDash([9, 6]);
  context.beginPath();
  context.moveTo(x1, y0);
  context.lineTo(x1, y1);
  context.stroke();
  context.setLineDash([]);
  if (x1 - x0 < 26) return;
  context.save();
  context.translate((x0 + x1) / 2 + 6, (y0 + y1) / 2);
  context.rotate(-Math.PI / 2);
  context.fillStyle = COLOURS.ink;
  context.textAlign = 'center';
  context.font = `700 18px ${CONDENSED}`;
  context.fillText(text, 0, 0);
  context.restore();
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
