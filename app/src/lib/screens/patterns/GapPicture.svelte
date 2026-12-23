<script lang="ts">
  import type { Point } from '#lib/model/geometry.js';
  import { boundsOf, edgeAt, svgPath } from '#lib/model/geometry.js';
  import type { SizedShape } from './pieces';

  interface Props {
    label: string;
    shape: SizedShape;
    /** The middle of the gap in the drawing. */
    at: Point;
    gap: number;
  }

  let { label, shape, at, gap }: Props = $props();

  const [WIDTH, HEIGHT] = [752, 528];
  const RADIUS = 118;
  const SMALL = 14;
  const LENS: Point = [WIDTH - RADIUS - 26, HEIGHT - RADIUS - 26];

  const box = $derived(boundsOf(shape.shape.outline));
  const scale = $derived(
    Math.min((WIDTH - 250) / (box.right - box.left), (HEIGHT - 170) / (box.high - box.low))
  );
  const place = $derived(([x, y]: Point): Point => [
    44 + (x - box.left) * scale,
    HEIGHT - 130 - (y - box.low) * scale
  ]);
  const spot = $derived(place(at));
  /** The straight line that closes the gap lies on the edge that is closest. */
  const bridge = $derived.by(() => {
    const [dx, dy] = edgeAt(shape.shape.outline, at);
    const end = (side: number): Point => near([at[0] + dx * gap * side, at[1] + dy * gap * side]);
    const [a, b] = [end(-0.5), end(0.5)];
    return `M${a[0]} ${a[1]}L${b[0]} ${b[1]}`;
  });
  /** From the small circle to the lens. */
  const cone = $derived.by(() => {
    const [dx, dy] = [LENS[0] - spot[0], LENS[1] - spot[1]];
    const length = Math.hypot(dx, dy) || 1;
    const [nx, ny] = [-dy / length, dx / length];
    const side = (s: number): string =>
      `${spot[0] + nx * SMALL * s} ${spot[1] + ny * SMALL * s}L${LENS[0] + nx * RADIUS * s} ${LENS[1] + ny * RADIUS * s}`;
    return `M${side(1)}M${side(-1)}`;
  });
  /** The gap is 70 pixels wide in the lens. */
  const zoom = $derived(70 / Math.max(gap, 0.05));
  const near = $derived(([x, y]: Point): Point => [
    LENS[0] + (x - at[0]) * zoom,
    LENS[1] - (y - at[1]) * zoom
  ]);
</script>

<svg role="img" aria-label={label} viewBox="0 0 {WIDTH} {HEIGHT}" class="block h-auto w-full">
  <defs>
    <clipPath id="lens"><circle cx={LENS[0]} cy={LENS[1]} r={RADIUS} /></clipPath>
  </defs>
  <path
    d={svgPath(shape.shape.outline, true, place)}
    fill={shape.ink.fill}
    stroke={shape.ink.line}
    stroke-width="4"
    stroke-linejoin="round"
    stroke-dasharray={shape.ink.dash.map((dash) => dash * 1.4).join(' ')}
  />
  <path d={cone} stroke="#15233B" stroke-width="1.5" />
  <circle cx={spot[0]} cy={spot[1]} r={SMALL} fill="none" stroke="#15233B" stroke-width="3" />
  <circle cx={LENS[0]} cy={LENS[1]} r={RADIUS} fill="#FCFDFD" />
  <g clip-path="url(#lens)">
    <path d={svgPath(shape.shape.outline, true, near)} fill={shape.ink.fill} stroke={shape.ink.line} stroke-width="5" />
    <path d={bridge} stroke="#15233B" stroke-width="22" stroke-linecap="round" />
    <path d={bridge} stroke="#FFE27A" stroke-width="15" stroke-linecap="round" />
  </g>
  <circle cx={LENS[0]} cy={LENS[1]} r={RADIUS} fill="none" stroke="#15233B" stroke-width="4" />
</svg>
