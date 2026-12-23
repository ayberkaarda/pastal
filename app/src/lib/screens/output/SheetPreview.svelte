<script lang="ts">
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import type { SheetsView } from '#lib/bindings/SheetsView.js';
  import { drawSheets, HEADS } from '#lib/editor/drawSheets.js';
  import { sceneOf } from '#lib/editor/scene.js';
  import {
    coverOf,
    neighbour,
    pageOf,
    sheetName,
    sheetUnder,
    type SheetAt
  } from '#lib/model/sheets.js';
  import { m } from '#lib/paraglide/messages.js';
  import { markers } from '#lib/state/markers.svelte.js';
  import type { Prepared } from '#lib/state/output.svelte.js';
  import DrawnMap from '#lib/ui/DrawnMap.svelte';
  import MoveButtons, { type Move } from '#lib/ui/MoveButtons.svelte';
  import PagePicture from './PagePicture.svelte';
  import ScaleCheck from './ScaleCheck.svelte';

  interface Props {
    order: OrderView;
    ready: Prepared;
    sheets: SheetsView;
  }

  let { order, ready, sheets }: Props = $props();

  const MAX_HEIGHT = 330;

  let wanted: SheetAt = $state.raw({ row: 0, column: 0 });
  /** Another paper can have fewer sheets. */
  const chosen = $derived(neighbour(sheets, wanted, 0, 0));
  const name = $derived(sheetName(chosen));
  const several = $derived(sheets.rows * sheets.columns > 1);
  const wide = $derived(sheets.paper_width > sheets.paper_height);
  const cover = $derived(coverOf(sheets));

  const loaded = $derived(markers.get(ready.view.marker));
  const scene = $derived(loaded ? sceneOf(loaded.view, loaded.shapes, order.cloth) : null);

  $effect(() => {
    void markers.epoch;
    void markers.load(ready.view.marker, order.sizes);
  });

  function sizeFor(width: number): { width: number; height: number; scale: number } {
    const border = 3;
    const scale = Math.max(
      0.001,
      Math.min(
        (width - HEADS.left - border) / cover.x,
        (MAX_HEIGHT - HEADS.top - border) / cover.y
      )
    );
    return {
      width: Math.min(width, HEADS.left + cover.x * scale + border),
      height: HEADS.top + cover.y * scale + border,
      scale
    };
  }

  let room = $state(0);

  const moves = $derived.by((): Move[] => {
    const to = (
      icon: Move['icon'],
      down: number,
      right: number,
      label: (inputs: { name: string }) => string
    ): Move => {
      const next = neighbour(sheets, chosen, down, right);
      const enabled = next.row !== chosen.row || next.column !== chosen.column;
      const text = enabled ? sheetName(next) : '';
      return {
        icon,
        label: enabled ? label({ name: text }) : label({ name: '–' }),
        text,
        enabled,
        go: () => {
          wanted = next;
        }
      };
    };
    const across =
      sheets.rows > 1 ? [to('up', -1, 0, m.sheet_above), to('down', 1, 0, m.sheet_below)] : [];
    return [to('back', 0, -1, m.sheet_before), ...across, to('forward', 0, 1, m.sheet_after)];
  });
</script>

{#if several && scene}
  <div class="w-full" bind:clientWidth={room}>
    <DrawnMap
      label={m.sheet_map({ name })}
      {sizeFor}
      draw={(context, ratio) => {
        drawSheets(context, scene, sheets, chosen, sizeFor(room), ratio);
      }}
      pick={(x, y) => {
        const { scale } = sizeFor(room);
        wanted = sheetUnder(sheets, (x - HEADS.left) / scale, (y - HEADS.top) / scale);
      }}
      move={(down, right) => {
        wanted = neighbour(sheets, chosen, down, right);
      }}
    />
  </div>
{/if}
{#snippet about()}
  <section aria-labelledby="sheet">
    <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
      <h2 id="sheet" class="text-section font-extrabold" aria-live="polite">
        {m.sheet_title({ name })}
      </h2>
      <MoveButtons label={m.sheet_neighbours()} {moves} />
    </div>
    <p class="mt-1 text-note">{m.sheet_text()}</p>
  </section>
{/snippet}
<!-- A long sheet needs the whole width. -->
{#if several && wide}{@render about()}{/if}
<div class={['grid gap-6', !wide && 'grid-cols-[250px_minmax(0,1fr)] max-sm:grid-cols-1']}>
  <PagePicture
    {ready}
    page={pageOf(sheets, chosen)}
    paper={{ width: sheets.paper_width, height: sheets.paper_height }}
    label={m.sheet_picture({ name })}
  />
  <div class="flex min-w-0 flex-col gap-4">
    {#if several && !wide}{@render about()}{/if}
    <ScaleCheck />
  </div>
</div>
