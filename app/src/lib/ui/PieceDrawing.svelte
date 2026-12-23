<script lang="ts" module>
  import type { ShapeView } from '#lib/bindings/ShapeView.js';
  import type { Ink } from '#lib/model/sizes.js';

  export interface Layer {
    readonly shape: ShapeView;
    readonly ink: Ink;
    /** Drawn as a thin line only. */
    readonly faint?: boolean;
  }
</script>

<script lang="ts">
  import { boundsOf, svgPath, union, type Point } from '#lib/model/geometry.js';

  interface Props {
    /** The same piece in one or more sizes; the first one is at the bottom. */
    layers: readonly Layer[];
    /** What the drawing shows, or nothing if a text beside it says so. */
    label?: string;
    width?: number;
    height?: number;
    stroke?: number;
    arrow?: boolean;
    /** Pixels per millimetre, to compare drawings. Fits the space if missing. */
    scale?: number | null;
    mirrored?: boolean;
    /** Filled with the colour of the size, for one large drawing. */
    filled?: boolean;
  }

  let {
    layers,
    label = '',
    width = 150,
    height = 60,
    stroke = 1.8,
    arrow = true,
    scale = null,
    mirrored = false,
    filled = false
  }: Props = $props();

  const box = $derived(union(layers.map((layer) => boundsOf(layer.shape.outline))));
  const fit = $derived(
    scale ??
      Math.min(
        (width - 2 * stroke) / Math.max(1, box.right - box.left),
        (height - 2 * stroke) / Math.max(1, box.high - box.low)
      )
  );
  const middle = $derived([(box.left + box.right) / 2, (box.low + box.high) / 2] as const);
  const place = $derived((point: Point): Point => [
    width / 2 + (point[0] - middle[0]) * fit,
    height / 2 + (point[1] - middle[1]) * fit * (mirrored ? 1 : -1)
  ]);
  const half = $derived(Math.min(38, ((box.right - box.left) * fit) / 4));
  const [x, y] = $derived([width / 2, height / 2]);
</script>

<svg
  role={label ? 'img' : undefined}
  aria-label={label || undefined}
  aria-hidden={label ? undefined : 'true'}
  viewBox="0 0 {width} {height}"
  class="block h-auto w-full"
>
  {#each layers as { shape, ink, faint }, index (index)}
    <path
      d={svgPath(shape.outline, true, place)}
      fill={index > 0 ? 'none' : filled ? ink.fill : '#EEF3F6'}
      stroke={ink.line}
      stroke-width={faint ? stroke * 0.7 : stroke}
      stroke-opacity={faint ? 0.6 : 1}
      stroke-dasharray={ink.dash.map((dash) => (dash * stroke) / 2.4).join(' ')}
    />
  {/each}
  {#if arrow}
    <path
      d="M{x - half} {y}H{x + half}M{x - half + 6} {y - 4}l-6 4 6 4M{x + half - 6} {y - 4}l6 4-6 4"
      fill="none"
      stroke="#15233B"
      stroke-width="2"
    />
  {/if}
</svg>
