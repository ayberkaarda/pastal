<script lang="ts">
  import type { Cloth } from '#lib/bindings/Cloth.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { ticks } from '#lib/editor/ruler.js';
  import { cm } from '#lib/i18n/format.js';
  import { apply, matrixOf, svgPath, type Point } from '#lib/model/geometry.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import { samplesOf } from './samples';

  interface Props {
    order: OrderView;
    cloth: Cloth;
    /** A click on the cloth, in millimetres from its start and lower side. */
    mark: (x: number, y: number) => void;
  }

  let { order, cloth, mark }: Props = $props();

  const WIDTH = 1376;
  const RULER = 34;
  const TALLEST = 350;
  let svg: SVGSVGElement;

  const usable = $derived(Math.max(1, cloth.width - 2 * cloth.selvedge));
  const table = $derived(order.room.max_length);
  const furthest = $derived(Math.max(0, ...cloth.flaws.map((flaw) => flaw.x + flaw.length)));
  const shown = $derived(Math.max(Math.min(table, usable * 4.12), furthest + 200));
  const scale = $derived(Math.min(WIDTH / (shown + 40), TALLEST / usable));
  const edge = $derived(Math.max(5, cloth.selvedge * scale));
  const top = $derived(RULER + edge);
  const bottom = $derived(top + usable * scale);
  const place = $derived(([x, y]: Point): Point => [x * scale, bottom - y * scale]);
  const samples = $derived(samplesOf(order, workspace.drawings, cloth));
  const patterned = $derived(cloth.repeat_x !== null || cloth.repeat_y !== null);
  const tile = $derived([(cloth.repeat_x ?? 100) * scale, (cloth.repeat_y ?? 100) * scale] as const);
  const right = $derived(Math.max(0, ...samples.map((sample) => sample.box.right)) * scale + 34);
  const room = $derived(WIDTH - right);
  const shrinks = $derived(cloth.shrinkage_length > 0 || cloth.shrinkage_width > 0);

  const direction = $derived.by((): readonly string[] => {
    switch (cloth.nap) {
      case 'none':
        return m.nap_none_text().split('\n');
      case 'one_way':
        return m.nap_one_way_text().split('\n');
      case 'per_garment':
        return m.nap_per_garment_text().split('\n');
    }
  });
  const notes = $derived([
    ...direction,
    ...(shrinks ? ['', ...m.shrinkage_text().split('\n')] : []),
    ...(cloth.flaws.length === 0 ? ['', ...m.no_flaws_text().split('\n')] : [])
  ]);

  function click(event: MouseEvent): void {
    const matrix = svg.getScreenCTM();
    if (!matrix) return;
    const at = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
    const [x, y] = [at.x / scale, (bottom - at.y) / scale];
    if (x >= 0 && x <= shown && y >= 0 && y <= usable) mark(x, y);
  }
</script>

<!-- Flaws can also be added with a button, so the drawing needs no keys of its own. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<svg
  bind:this={svg}
  role="img"
  aria-label={m.cloth_picture({ width: cm(usable, 0), count: cloth.flaws.length })}
  viewBox="0 0 {WIDTH} {bottom + edge + 2}"
  class="block h-auto w-full cursor-crosshair"
  font-family="Sofia Sans, Segoe UI, sans-serif"
  onclick={click}
>
  <defs>
    <pattern id="edge" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
      <rect width="8" height="8" fill="#fff" />
      <rect width="3" height="8" fill="#8296A6" />
    </pattern>
    <pattern
      id="repeat"
      width={tile[0]}
      height={tile[1]}
      patternUnits="userSpaceOnUse"
      x={-tile[0] / 2}
      y={bottom - tile[1] / 2}
    >
      <rect width={tile[0]} height={tile[1]} fill="#F1F3EC" />
      {#if cloth.repeat_x !== null}
        <rect x={tile[0] * 0.32} width={tile[0] * 0.36} height={tile[1]} fill="#3E7A66" fill-opacity="0.34" />
        <rect x={tile[0] * 0.485} width={tile[0] * 0.03} height={tile[1]} fill="#12352B" fill-opacity="0.9" />
        <rect x={tile[0] * 0.06} width={tile[0] * 0.035} height={tile[1]} fill="#B07A1E" fill-opacity="0.75" />
      {/if}
      {#if cloth.repeat_y !== null}
        <rect y={tile[1] * 0.32} width={tile[0]} height={tile[1] * 0.36} fill="#3E7A66" fill-opacity="0.34" />
        <rect y={tile[1] * 0.485} width={tile[0]} height={tile[1] * 0.03} fill="#12352B" fill-opacity="0.9" />
        <rect y={tile[1] * 0.06} width={tile[0]} height={tile[1] * 0.035} fill="#B07A1E" fill-opacity="0.75" />
      {/if}
    </pattern>
  </defs>
  <g font-size="17" font-weight="700" fill="#15233B">
    {#each ticks(0, shown, scale) as { at, label } (at)}
      <path d="M{at * scale + 1} {RULER - 3}v{label === null ? -6 : -13}" stroke="#15233B" stroke-width="2" />
      {#if label !== null}
        {const last = $derived(at * scale > WIDTH - 30)}
        <text
          x={at * scale - (last ? 8 : 0)}
          y="14"
          text-anchor={at === 0 ? 'start' : last ? 'end' : 'middle'}>{label}</text
        >
      {/if}
    {/each}
  </g>
  <rect y={RULER} width={WIDTH} height={edge} fill="url(#edge)" />
  <rect y={bottom} width={WIDTH} height={edge} fill="url(#edge)" />
  <rect
    y={top}
    width={WIDTH}
    height={usable * scale}
    fill={patterned ? 'url(#repeat)' : '#FFFFFF'}
  />
  <path d="M0 {top}H{WIDTH}M0 {bottom}H{WIDTH}" stroke="#15233B" stroke-width="2" />
  {#if table <= shown}
    <path d="M{table * scale} 6V{bottom + edge}" stroke="#15233B" stroke-width="5" />
  {/if}
  {#if cloth.nap === 'one_way'}
    {#each [0.2, 0.5, 0.8] as share (share)}
      <path
        d="M{80 * scale} {top + usable * scale * share}h{640 * scale}m-16-10l16 10-16 10"
        fill="none"
        stroke="#15233B"
        stroke-width="4.5"
      />
    {/each}
  {/if}
  {#each samples as sample (sample.key)}
    {const matrix = $derived(matrixOf(sample.pose))}
    {const [x, y] = $derived(place([
      (sample.box.left + sample.box.right) / 2,
      (sample.box.low + sample.box.high) / 2
    ]))}
    <path
      d={svgPath(sample.outline, true, (point) => place(apply(matrix, point)))}
      fill={sample.ink.fill}
      fill-opacity={patterned ? 0.62 : 1}
      stroke={sample.ink.line}
      stroke-width="3"
      stroke-linejoin="round"
      stroke-dasharray={sample.ink.dash.join(' ')}
    />
    {#if shrinks}
      <path
        d={svgPath(sample.original, true, (point) => place(apply(matrix, point)))}
        fill="none"
        stroke="#15233B"
        stroke-width="1.8"
        stroke-dasharray="2 4"
      />
    {/if}
    {#if patterned}
      <rect x={x - 26} y={y - 24} width="52" height="42" rx="4" fill="#fff" />
    {/if}
    {const low = $derived((sample.box.high - sample.box.low) * scale < 92)}
    {const arrow = $derived(y + (low ? 20 : 26))}
    <g text-anchor="middle" fill={sample.ink.line} font-family="Sofia Sans Condensed, Arial Narrow, sans-serif">
      {#if low}
        <text {x} y={y + 6} font-size="17" font-weight="600"
          >{patterned ? '' : `${sample.name} `}<tspan font-size="30" font-weight="800"
            >{sample.size ?? ''}</tspan
          ></text
        >
      {:else}
        <text {x} y={y - 22} font-size="17" font-weight="600">{patterned ? '' : sample.name}</text>
        <text {x} y={y + 10} font-size="36" font-weight="800">{sample.size ?? ''}</text>
      {/if}
    </g>
    <path
      d="M{x - 28} {arrow}h56M{x - 21} {arrow - 4}l-7 4 7 4M{x + 21} {arrow - 4}l7 4-7 4"
      fill="none"
      stroke={sample.ink.line}
      stroke-width="2.2"
    />
  {/each}
  {#if room > 240}
    <g transform="translate({right} {top + (usable * scale - notes.length * 24) / 2 + 14})">
      {#if patterned}
        <rect
          x="-14"
          y="-30"
          width={Math.min(room - 10, Math.max(...notes.map((line) => line.length)) * 8.4 + 28)}
          height={notes.length * 24 + 24}
          rx="4"
          fill="#fff"
        />
      {/if}
      {#each notes as line, i (i)}
        <text y={i * 24} font-size="18" font-weight="600" fill="#15233B">{line}</text>
      {/each}
    </g>
  {/if}
  {#each cloth.flaws as flaw, i (i)}
    {const [x, y] = $derived(place([flaw.x, flaw.y + flaw.width]))}
    {const w = $derived(Math.max(6, flaw.length * scale))}
    {const h = $derived(Math.max(6, flaw.width * scale))}
    <rect {x} {y} width={w} height={h} fill="#FFE27A" stroke="#15233B" stroke-width="2.5" />
    <path d="M{x} {y}l{w} {h}M{x + w} {y}l{-w} {h}" stroke="#15233B" stroke-width="2" />
    <circle cx={x + w / 2} cy={y - 20 < top + 14 ? y + h + 20 : y - 20} r="15" fill="#FFE27A" stroke="#15233B" stroke-width="2.5" />
    <text
      x={x + w / 2}
      y={(y - 20 < top + 14 ? y + h + 20 : y - 20) + 6}
      text-anchor="middle"
      font-size="18"
      font-weight="800"
      fill="#15233B">{i + 1}</text
    >
  {/each}
</svg>
