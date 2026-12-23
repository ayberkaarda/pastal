import type { Box, Point } from './geometry';

/** An angle of a line without a direction: above -90 and up to 90 degrees. */
export function lineAngle(degrees: number): number {
  const turn = ((degrees % 180) + 180) % 180;
  return turn > 90 ? turn - 180 : turn;
}

/** The angle of the line through two points, or null if they are too close. */
export function angleThrough(a: Point, b: Point): number | null {
  if (Math.hypot(b[0] - a[0], b[1] - a[1]) < 5) return null;
  const degrees = (Math.atan2(b[1] - a[1], b[0] - a[0]) * 180) / Math.PI;
  return Math.round(lineAngle(degrees) * 10) / 10;
}

/** Along the longer side of a piece. */
export function alongAngle(box: Box): number {
  return box.right - box.left >= box.high - box.low ? 0 : 90;
}
