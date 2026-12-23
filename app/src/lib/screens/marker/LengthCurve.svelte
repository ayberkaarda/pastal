<script lang="ts">
  import { clock, fixed } from '#lib/i18n/format.js';
  import { m } from '#lib/paraglide/messages.js';
  import type { Search } from '#lib/state/jobs.svelte.js';

  let { search }: { search: Search } = $props();

  const [WIDTH, HEIGHT] = [560, 176];
  const [LEFT, RIGHT, TOP, BOTTOM] = [58, 552, 12, 146];
  const GRID = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000];

  /** The length over time, in centimetres. It only ever goes down. */
  const steps = $derived([
    ...(search.startLength === null ? [] : [{ at: 0, length: search.startLength / 10 }]),
    ...search.improvements.map(({ at, length }) => ({ at, length: length / 10 }))
  ]);
  const last = $derived(steps[steps.length - 1] ?? null);
  const range = $derived.by(() => {
    const [high, low] = [steps[0]?.length ?? 1, last?.length ?? 1];
    const span = Math.max(high - low, high * 0.01, 1);
    const grid = GRID.find((step) => (span * 1.3) / step <= 3) ?? 2000;
    return {
      grid,
      low: Math.floor((low - span * 0.15) / grid) * grid,
      high: Math.ceil((high + span * 0.1) / grid) * grid
    };
  });
  const x = $derived((at: number) => LEFT + ((RIGHT - LEFT) * Math.min(at, search.seconds)) / search.seconds);
  const y = $derived(
    (length: number) => TOP + ((BOTTOM - TOP) * (range.high - length)) / (range.high - range.low)
  );
  const lines = $derived(
    Array.from(
      { length: Math.round((range.high - range.low) / range.grid) + 1 },
      (_, i) => range.low + i * range.grid
    )
  );
  /** Whole seconds on the axis: quarters of two minutes, thirds of thirty seconds. */
  const marks = $derived(search.seconds % 60 === 0 ? [0, 0.25, 0.5, 0.75, 1] : [0, 1 / 3, 2 / 3, 1]);
  const path = $derived(
    steps.map(({ at, length }, i) => (i === 0 ? `M${x(at)} ${y(length)}` : `H${x(at)}V${y(length)}`)).join('')
  );
  const head = $derived(last ? { x: x(search.elapsed), y: y(last.length) } : null);
</script>

<svg
  role="img"
  aria-label={last
    ? m.curve_label({ from: `${fixed(steps[0]?.length ?? 0, 1)} cm`, to: `${fixed(last.length, 1)} cm` })
    : m.curve_empty()}
  viewBox="0 0 {WIDTH} {HEIGHT}"
  class="block h-auto max-h-[200px] w-full"
  font-family="Sofia Sans, Segoe UI, sans-serif"
>
  <rect x={x(search.elapsed)} y={TOP} width={RIGHT - x(search.elapsed)} height={BOTTOM - TOP} fill="#EEF3F6" />
  {#each lines as length (length)}
    <path d="M{LEFT} {y(length)}H{RIGHT}" stroke="#8296A6" stroke-width="1" />
    <text x={LEFT - 8} y={y(length) + 5} text-anchor="end" font-size="16" font-weight="600" fill="#15233B">
      {fixed(length, 0)}
    </text>
  {/each}
  {#each marks as share (share)}
    <text
      x={LEFT + (RIGHT - LEFT) * share}
      y={HEIGHT - 8}
      text-anchor={share === 0 ? 'start' : share === 1 ? 'end' : 'middle'}
      font-size="16"
      font-weight="600"
      fill="#15233B">{clock(search.seconds * share)}</text
    >
  {/each}
  {#if head && last}
    <path d="{path}H{head.x}" fill="none" stroke="#15233B" stroke-width="4" stroke-linejoin="round" />
    {#each steps as step, i (i)}
      <circle cx={x(step.at)} cy={y(step.length)} r="4.5" fill="#15233B" />
    {/each}
    <circle cx={head.x} cy={head.y} r="9.5" fill="#FFE27A" stroke="#15233B" stroke-width="3.5" />
    <text
      x={head.x > WIDTH - 180 ? head.x - 18 : head.x + 20}
      y={head.y > TOP + 24 ? head.y - 8 : head.y + 24}
      text-anchor={head.x > WIDTH - 180 ? 'end' : 'start'}
      font-family="Sofia Sans Condensed, Arial Narrow, sans-serif"
      font-size="24"
      font-weight="800"
      fill="#15233B">{fixed(last.length, 1)} cm</text
    >
  {/if}
</svg>
