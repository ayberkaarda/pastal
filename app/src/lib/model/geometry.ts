export type Point = readonly [number, number];

/** A rectangle in millimetres. */
export interface Box {
  readonly left: number;
  readonly right: number;
  readonly low: number;
  readonly high: number;
}

/** How a piece lies: mirrored at the x axis, turned counterclockwise, moved. */
export interface Pose {
  readonly x: number;
  readonly y: number;
  readonly degrees: number;
  readonly mirrored: boolean;
}

/** A pose as numbers that are quick to apply: x' = ax + cy + x, y' = bx + dy + y. */
export interface Matrix {
  readonly a: number;
  readonly b: number;
  readonly c: number;
  readonly d: number;
  readonly x: number;
  readonly y: number;
}

/** The largest circle inside an outline, for the name of a piece. */
export interface Spot {
  readonly x: number;
  readonly y: number;
  readonly radius: number;
}

export function matrixOf(pose: Pose): Matrix {
  const angle = (pose.degrees * Math.PI) / 180;
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);
  const side = pose.mirrored ? -1 : 1;
  return { a: cos, b: sin, c: -sin * side, d: cos * side, x: pose.x, y: pose.y };
}

export function apply(m: Matrix, [x, y]: Point): Point {
  return [m.a * x + m.c * y + m.x, m.b * x + m.d * y + m.y];
}

/** Undoes `apply`. The matrix never scales, so its inverse is its transpose. */
export function undo(m: Matrix, [x, y]: Point): Point {
  const [dx, dy] = [x - m.x, y - m.y];
  return [m.a * dx + m.b * dy, m.c * dx + m.d * dy];
}

export function boundsOf(points: readonly Point[], m?: Matrix): Box {
  let [left, right, low, high] = [Infinity, -Infinity, Infinity, -Infinity];
  for (const point of points) {
    const [x, y] = m ? apply(m, point) : point;
    if (x < left) left = x;
    if (x > right) right = x;
    if (y < low) low = y;
    if (y > high) high = y;
  }
  return points.length > 0 ? { left, right, low, high } : { left: 0, right: 0, low: 0, high: 0 };
}

export function union(boxes: readonly Box[]): Box {
  return boundsOf(boxes.flatMap((b): Point[] => [[b.left, b.low], [b.right, b.high]]));
}

export function overlaps(a: Box, b: Box): boolean {
  return a.left <= b.right && b.left <= a.right && a.low <= b.high && b.low <= a.high;
}

export function contains(outline: readonly Point[], [x, y]: Point): boolean {
  let inside = false;
  let previous = outline[outline.length - 1];
  for (const point of outline) {
    if (previous && point[1] > y !== previous[1] > y) {
      const at = ((previous[0] - point[0]) * (y - point[1])) / (previous[1] - point[1]) + point[0];
      if (x < at) inside = !inside;
    }
    previous = point;
  }
  return inside;
}

function distanceToOutline(outline: readonly Point[], [x, y]: Point): number {
  let best = Infinity;
  let previous = outline[outline.length - 1];
  for (const point of outline) {
    if (previous) {
      const [dx, dy] = [point[0] - previous[0], point[1] - previous[1]];
      const length = dx * dx + dy * dy;
      const along = length > 0 ? ((x - previous[0]) * dx + (y - previous[1]) * dy) / length : 0;
      const t = Math.min(1, Math.max(0, along));
      best = Math.min(best, (previous[0] + t * dx - x) ** 2 + (previous[1] + t * dy - y) ** 2);
    }
    previous = point;
  }
  return Math.sqrt(best);
}

/** The direction of the edge that is closest to a point, as a unit vector. */
export function edgeAt(outline: readonly Point[], at: Point): Point {
  let best = { distance: Infinity, direction: [1, 0] as Point };
  outline.forEach((end, i) => {
    const start = outline.at(i - 1) ?? end;
    const length = Math.hypot(end[0] - start[0], end[1] - start[1]);
    if (length < 1e-9) return;
    const distance = distanceToOutline([start, end], at);
    const direction: Point = [(end[0] - start[0]) / length, (end[1] - start[1]) / length];
    if (distance < best.distance) best = { distance, direction };
  });
  return best.direction;
}

const STEPS = 16;
const ROUNDS = 4;

/** Searches on a grid that gets finer. Among equal places the middle one wins. */
export function roomiestSpot(outline: readonly Point[]): Spot {
  const box = boundsOf(outline);
  const middle: Point = [(box.left + box.right) / 2, (box.low + box.high) / 2];
  let best = { x: middle[0], y: middle[1], radius: 0, score: -Infinity };
  let [width, height] = [box.right - box.left, box.high - box.low];
  for (let round = 0; round < ROUNDS; round++) {
    const { x: cx, y: cy } = best;
    for (let i = 0; i <= STEPS; i++) {
      for (let j = 0; j <= STEPS; j++) {
        const x = cx + (i / STEPS - 0.5) * width;
        const y = cy + (j / STEPS - 0.5) * height;
        if (!contains(outline, [x, y])) continue;
        const radius = distanceToOutline(outline, [x, y]);
        const score = radius - 0.05 * Math.hypot(x - middle[0], y - middle[1]);
        if (score > best.score) best = { x, y, radius, score };
      }
    }
    width /= STEPS / 2;
    height /= STEPS / 2;
  }
  return { x: best.x, y: best.y, radius: best.radius };
}

/** The angle between two directions that differ by less than half a turn. */
export function angleBetween(a: number, b: number): number {
  const difference = (((a - b) % 360) + 540) % 360;
  return Math.abs(difference - 180);
}

/** The allowed direction that is closest to an angle. */
export function nearestDirection(directions: readonly number[], degrees: number): number {
  let best = directions[0] ?? 0;
  for (const direction of directions) {
    if (angleBetween(direction, degrees) < angleBetween(best, degrees)) best = direction;
  }
  return best;
}

/** The allowed direction after the current one. */
export function nextDirection(directions: readonly number[], degrees: number): number {
  const index = directions.indexOf(nearestDirection(directions, degrees));
  return directions[(index + 1) % directions.length] ?? 0;
}

/** An SVG path. y points up in the data and down on the screen. */
export function svgPath(points: readonly Point[], closed: boolean, place: (p: Point) => Point): string {
  const parts = points.map((point, index) => {
    const [x, y] = place(point);
    return `${index === 0 ? 'M' : 'L'}${x.toFixed(1)} ${y.toFixed(1)}`;
  });
  return parts.join('') + (closed ? 'Z' : '');
}
