<script lang="ts">
  import type { Point } from '#lib/model/geometry.js';
  import { boundsOf, svgPath } from '#lib/model/geometry.js';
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
  <path d="M{spot[0]} {spot[1]}L{LENS[0]} {LENS[1]}" stroke="#15233B" stroke-width="2" />
  <circle cx={spot[0]} cy={spot[1]} r="13" fill="none" stroke="#15233B" stroke-width="3" />
  <circle cx={LENS[0]} cy={LENS[1]} r={RADIUS} fill="#FCFDFD" />
  <g clip-path="url(#lens)">
    <path d={svgPath(shape.shape.outline, true, near)} fill={shape.ink.fill} stroke={shape.ink.line} stroke-width="5" />
    <rect x={LENS[0] - 42} y={LENS[1] - 42} width="84" height="84" fill="#FFE27A" fill-opacity="0.55" />
  </g>
  <circle cx={LENS[0]} cy={LENS[1]} r={RADIUS} fill="none" stroke="#15233B" stroke-width="4" />
</svg>
