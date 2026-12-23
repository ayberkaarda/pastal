<script lang="ts">
  import { boundsOf, svgPath, union, type Point } from '#lib/model/geometry.js';
  import { m } from '#lib/paraglide/messages.js';
  import type { SizedShape } from './pieces';

  interface Props {
    label: string;
    shapes: readonly SizedShape[];
    siblings: readonly SizedShape[];
    /** The angle that is shown as a dashed line. */
    angle: number | null;
    /** Set while the user draws the line. */
    points: readonly Point[] | null;
    pick: (point: Point) => void;
  }

  let { label, shapes, siblings, angle, points, pick }: Props = $props();

  const [WIDTH, HEIGHT] = [752, 528];
  let svg: SVGSVGElement;

  const box = $derived(union([...shapes, ...siblings].map(({ shape }) => boundsOf(shape.outline))));
  const scale = $derived(
    Math.min((WIDTH - 120) / (box.right - box.left), (HEIGHT - 100) / (box.high - box.low))
  );
  const place = $derived(([x, y]: Point): Point => [
    WIDTH / 2 + (x - (box.left + box.right) / 2) * scale,
    HEIGHT / 2 - (y - (box.low + box.high) / 2) * scale
  ]);
  const top = $derived(shapes[shapes.length - 1]);

  /** The dashed line through the middle of the piece, with its two tips. */
  const line = $derived.by(() => {
    if (angle === null) return null;
    const turn = (-angle * Math.PI) / 180;
    const half = Math.min(190, (Math.min(box.right - box.left, box.high - box.low) * scale) / 2.6);
    const [dx, dy] = [Math.cos(turn), Math.sin(turn)];
    const [cx, cy] = [WIDTH / 2, HEIGHT / 2 + 40];
    const tip = (end: number): string => {
      const at = (along: number, across: number): string =>
        `${(cx + dx * along - dy * across).toFixed(1)} ${(cy + dy * along + dx * across).toFixed(1)}`;
      return `M${at(end * (half - 15), 8)}L${at(end * half, 0)}L${at(end * (half - 15), -8)}Z`;
    };
    const body = half - 12;
    return {
      body: `M${cx - dx * body} ${cy - dy * body}L${cx + dx * body} ${cy + dy * body}`,
      tips: tip(-1) + tip(1)
    };
  });

  function click(event: MouseEvent): void {
    const matrix = svg.getScreenCTM();
    if (points === null || !matrix) return;
    const at = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
    pick([
      (at.x - WIDTH / 2) / scale + (box.left + box.right) / 2,
      (HEIGHT / 2 - at.y) / scale + (box.low + box.high) / 2
    ]);
  }
</script>

<!-- The angle can also be typed, so the drawing needs no keys of its own. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<svg
  bind:this={svg}
  role="img"
  aria-label={label}
  viewBox="0 0 {WIDTH} {HEIGHT}"
  class="block h-auto w-full"
  style:cursor={points === null ? 'default' : 'crosshair'}
  onclick={click}
>
  {#each siblings as { index, shape, ink } (index)}
    <path
      d={svgPath(shape.outline, true, place)}
      fill="none"
      stroke={ink.line}
      stroke-width="2"
      stroke-opacity="0.55"
      stroke-dasharray={ink.dash.join(' ')}
    />
  {/each}
  {#each shapes as { index, shape, ink }, i (index)}
    <path
      d={svgPath(shape.outline, true, place)}
      fill={i === 0 ? ink.fill : 'none'}
      stroke={ink.line}
      stroke-width="4.5"
      stroke-linejoin="round"
      stroke-dasharray={ink.dash.map((dash) => dash * 1.4).join(' ')}
    />
    {#each shape.lines as inner, j (j)}
      <path
        d={svgPath(inner.points, inner.closed, place)}
        fill="none"
        stroke={ink.line}
        stroke-width="1.6"
      />
    {/each}
  {/each}
  {#if top?.size}
    <text
      x={WIDTH / 2}
      y={HEIGHT / 2 - 6}
      text-anchor="middle"
      font-family="Sofia Sans Condensed, Arial Narrow, sans-serif"
      font-size="56"
      font-weight="800"
      fill={top.ink.line}>{shapes.length === 1 ? top.size : shapes.map((s) => s.size).join(' ')}</text
    >
  {/if}
  {#if line}
    <path d={line.body} fill="none" stroke="#15233B" stroke-width="6" stroke-dasharray="16 8" />
    <path d={line.tips} fill="#15233B" stroke="#15233B" stroke-width="3" stroke-linejoin="round" />
  {/if}
  {#each points ?? [] as point, i (i)}
    {const [x, y] = $derived(place(point))}
    <circle cx={x} cy={y} r="9" fill="#FFE27A" stroke="#15233B" stroke-width="3" />
  {/each}
  {#if points?.length === 0}
    <text
      x={WIDTH / 2}
      y={HEIGHT - 16}
      text-anchor="middle"
      font-family="Sofia Sans, sans-serif"
      font-size="19"
      font-weight="700"
      fill="#15233B">{m.grain_pick()}</text
    >
  {/if}
</svg>
