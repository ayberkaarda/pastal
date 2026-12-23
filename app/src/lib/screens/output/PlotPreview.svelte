<script lang="ts">
  import { drawPlot, type Plot } from '#lib/editor/plot.js';
  import { COLOURS } from '#lib/editor/pen.js';
  import { metres, shortCm } from '#lib/i18n/format.js';
  import { m } from '#lib/paraglide/messages.js';
  import DrawnMap from '#lib/ui/DrawnMap.svelte';
  import MoveButtons, { type Move } from '#lib/ui/MoveButtons.svelte';

  let { plot }: { plot: Plot } = $props();

  const BORDER = 3;
  const MAX_HEIGHT = 330;
  /** Height of the part that is shown closely, in pixels, and its scale. */
  const PART_HEIGHT = 330;
  const PART_SCALE = 0.9;

  let room = $state(0);
  let part: HTMLCanvasElement | undefined = $state();
  let wanted = $state.raw({ x: 0, y: 0 });

  const view = $derived({
    width: Math.min(plot.length, (room - 4) / PART_SCALE),
    height: Math.min(plot.width, PART_HEIGHT / PART_SCALE)
  });
  /** The upper left corner of the part, from the start and the upper side. */
  const at = $derived(kept(wanted.x, wanted.y));

  function kept(x: number, y: number): { x: number; y: number } {
    const within = (value: number, most: number): number => Math.max(0, Math.min(value, most));
    return { x: within(x, plot.length - view.width), y: within(y, plot.width - view.height) };
  }

  function sizeFor(width: number): { width: number; height: number; scale: number } {
    const scale = Math.max(
      0.001,
      Math.min((width - 2 * BORDER) / plot.length, (MAX_HEIGHT - 2 * BORDER) / plot.width)
    );
    return {
      width: Math.min(width, plot.length * scale + 2 * BORDER),
      height: plot.width * scale + 2 * BORDER,
      scale
    };
  }

  function drawWhole(context: CanvasRenderingContext2D, ratio: number): void {
    const { width, height, scale } = sizeFor(room);
    const left = -BORDER / scale;
    drawPlot(context, plot, { left, high: plot.width - left, scale, width, height }, ratio);
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    const box = [
      BORDER + at.x * scale,
      BORDER + at.y * scale,
      view.width * scale,
      view.height * scale
    ] as const;
    context.globalCompositeOperation = 'multiply';
    context.fillStyle = COLOURS.marker;
    context.fillRect(...box);
    context.globalCompositeOperation = 'source-over';
    context.strokeStyle = COLOURS.ink;
    context.lineWidth = 4;
    context.strokeRect(...box);
  }

  $effect(() => {
    const context = part?.getContext('2d');
    if (!part || !context || room < 1) return;
    const [target, window_] = [
      part,
      {
        left: at.x,
        high: plot.width - at.y,
        scale: PART_SCALE,
        width: view.width * PART_SCALE,
        height: view.height * PART_SCALE
      }
    ];
    const ratio = window.devicePixelRatio;
    target.width = Math.round(window_.width * ratio);
    target.height = Math.round(window_.height * ratio);
    drawPlot(context, plot, window_, ratio);
  });

  function move(down: number, right: number): void {
    wanted = kept(at.x + (right * view.width) / 2, at.y + (down * view.height) / 2);
  }

  const range = $derived({ from: metres(at.x), to: metres(at.x + view.width) });

  const moves = $derived.by((): Move[] => {
    const to = (icon: Move['icon'], down: number, right: number, label: string): Move => {
      const next = kept(at.x + right, at.y + down);
      const enabled = next.x !== at.x || next.y !== at.y;
      return { icon, label, enabled, go: () => { move(down, right); } };
    };
    return [
      to('back', 0, -1, m.part_before()),
      to('up', -1, 0, m.part_above()),
      to('down', 1, 0, m.part_below()),
      to('forward', 0, 1, m.part_after())
    ];
  });
</script>

<div class="flex flex-col gap-4" bind:clientWidth={room}>
  <DrawnMap
    label={m.plot_map({ length: metres(plot.length) })}
    {sizeFor}
    draw={drawWhole}
    pick={(x, y) => {
      const { scale } = sizeFor(room);
      wanted = kept(
        (x - BORDER) / scale - view.width / 2,
        (y - BORDER) / scale - view.height / 2
      );
    }}
    {move}
  />
  <section aria-labelledby="part">
    <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
      <h2 id="part" class="text-section font-extrabold" aria-live="polite">{m.part_title(range)}</h2>
      <MoveButtons label={m.part_move()} {moves} />
    </div>
    <div class="mt-2 w-fit border-2 border-ink bg-white" role="img" aria-label={m.part_picture(range)}>
      <canvas
        bind:this={part}
        class="block"
        aria-hidden="true"
        style:width="{view.width * PART_SCALE}px"
        style:height="{view.height * PART_SCALE}px"
      ></canvas>
    </div>
    <p class="mt-2 text-note">{m.plot_letters()}</p>
  </section>
  <section class="rounded-card bg-table p-5" aria-labelledby="measure">
    <h2 id="measure" class="text-lead font-extrabold">{m.plot_measure_title()}</h2>
    <p class="text-note">
      {m.plot_measure({ length: metres(plot.length, 3), width: shortCm(plot.width) })}
    </p>
  </section>
</div>
