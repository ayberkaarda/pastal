import type { Box, Point } from '#lib/model/geometry.js';

/** Space above the cloth for the ruler, in pixels. */
export const RULER = 36;
/** Space below the cloth. */
export const FOOT = 4;
const LARGEST = 4;
/** Cloth is never drawn lower than this if the whole marker is too long. */
const LOWEST_CLOTH = 250;

/** Which part of the cloth is on the screen. */
export interface Camera {
  /** Pixels per millimetre. */
  readonly scale: number;
  /** The place on the cloth at the left edge. */
  readonly left: number;
  /** The place on the cloth directly below the ruler. */
  readonly high: number;
}

export interface Frame {
  /** The size of the canvas in pixels. */
  readonly width: number;
  readonly height: number;
  /** The size of the cloth in millimetres. */
  readonly length: number;
  readonly across: number;
}

function wholeScale(frame: Frame): number {
  return Math.min(frame.width / frame.length, (frame.height - RULER - FOOT) / frame.across);
}

/** Shows the whole marker, or as much of a very long one as can be read. */
export function readable(frame: Frame): Camera {
  const high = (frame.height - RULER - FOOT) / frame.across;
  const scale = Math.max(wholeScale(frame), Math.min(high, LOWEST_CLOTH / frame.across));
  return clamp({ scale, left: 0, high: frame.across }, frame);
}

export function whole(frame: Frame): Camera {
  return clamp({ scale: wholeScale(frame), left: 0, high: frame.across }, frame);
}

/** Keeps the cloth on the screen. */
export function clamp(camera: Camera, frame: Frame): Camera {
  const scale = Math.min(LARGEST, Math.max(wholeScale(frame), camera.scale));
  const [width, height] = [frame.width / scale, (frame.height - RULER - FOOT) / scale];
  const left = Math.max(0, Math.min(camera.left, frame.length - width));
  const high =
    height >= frame.across
      ? frame.across
      : Math.min(frame.across, Math.max(camera.high, height));
  return { scale, left, high };
}

/** Zooms so that the place under the pointer stays there. */
export function zoomAt(camera: Camera, frame: Frame, factor: number, [x, y]: Point): Camera {
  const [atX, atY] = toCloth(camera, [x, y]);
  const scale = Math.min(LARGEST, Math.max(wholeScale(frame), camera.scale * factor));
  return clamp({ scale, left: atX - x / scale, high: atY + (y - RULER) / scale }, frame);
}

export function pan(camera: Camera, frame: Frame, dx: number, dy: number): Camera {
  const { scale } = camera;
  return clamp({ scale, left: camera.left - dx / scale, high: camera.high + dy / scale }, frame);
}

/** Moves as little as possible until a box can be seen. */
export function reveal(camera: Camera, frame: Frame, box: Box): Camera {
  const view = visible(camera, frame);
  const margin = 20 / camera.scale;
  const shift = (low: number, high: number, from: number, to: number): number => {
    if (low < from) return low - from - margin;
    return high > to ? high - to + margin : 0;
  };
  const dx = shift(box.left, box.right, view.left, view.right);
  const dy = shift(box.low, box.high, view.low, view.high);
  if (dx === 0 && dy === 0) return camera;
  return clamp({ ...camera, left: camera.left + dx, high: camera.high + dy }, frame);
}

export function visible(camera: Camera, frame: Frame): Box {
  return {
    left: camera.left,
    right: camera.left + frame.width / camera.scale,
    low: camera.high - (frame.height - RULER) / camera.scale,
    high: camera.high + RULER / camera.scale
  };
}

export function toCloth(camera: Camera, [x, y]: Point): Point {
  return [camera.left + x / camera.scale, camera.high - (y - RULER) / camera.scale];
}

export function toScreen(camera: Camera, [x, y]: Point): Point {
  return [(x - camera.left) * camera.scale, (camera.high - y) * camera.scale + RULER];
}
