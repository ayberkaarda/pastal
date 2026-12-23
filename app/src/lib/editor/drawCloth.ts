import type { FlawArea } from '#lib/bindings/FlawArea.js';
import { FOOT, RULER, toScreen, visible } from './camera';
import { COLOURS, CONDENSED, SANS, toPixels, type Pen } from './pen';
import { ticks } from './ruler';
import type { Scene } from './scene';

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
