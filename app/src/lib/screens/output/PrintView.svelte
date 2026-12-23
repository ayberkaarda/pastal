<script lang="ts">
  import { untrack } from 'svelte';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { plotOf } from '#lib/editor/plot.js';
  import { metres, shortCm } from '#lib/i18n/format.js';
  import { fileName, offeredMarkers, requestFor } from '#lib/i18n/output.js';
  import { m } from '#lib/paraglide/messages.js';
  import { output } from '#lib/state/output.svelte.js';
  import FormatChoice from './FormatChoice.svelte';
  import MarkerChoice from './MarkerChoice.svelte';
  import OutputHead from './OutputHead.svelte';
  import PlotterForm from './PlotterForm.svelte';
  import PlotPreview from './PlotPreview.svelte';
  import Preparing from './Preparing.svelte';
  import SaveState from './SaveState.svelte';
  import SheetPreview from './SheetPreview.svelte';

  let { order }: { order: OrderView } = $props();

  const offered = $derived(offeredMarkers(order));
  const chosen = $derived(offered.find(({ marker }) => marker === output.marker) ?? offered[0]);
  const request = $derived(
    chosen ? requestFor(order, chosen, output.format, output.plotter) : null
  );
  const ready = $derived(output.ready);
  const plot = $derived(ready ? plotOf(ready.view, ready.request.format) : null);
  const number = $derived(chosen?.number ?? 1);

  $effect(() => {
    const wanted = request;
    if (wanted) untrack(() => void output.prepare(wanted));
  });

  const head = $derived.by((): { title: string; text: string } => {
    if (!ready) {
      return output.failure && !output.preparing
        ? { title: m.sheets_title_failed({ number }), text: '' }
        : { title: m.sheets_title_preparing({ number }), text: m.sheets_preparing() };
    }
    const { view } = ready;
    if (view.sheets) {
      const { rows, columns, overlap, paper_width, paper_height } = view.sheets;
      const count = rows * columns;
      return count === 1
        ? {
            title: m.sheets_title_one({ number }),
            text: m.sheets_intro_one({ length: metres(paper_width), width: shortCm(paper_height) })
          }
        : {
            title: m.sheets_title({ number, count }),
            text: m.sheets_intro({ rows, columns, overlap: shortCm(overlap) })
          };
    }
    const count = view.plot?.length ?? 1;
    return {
      title: count > 1 ? m.plot_title_frames({ number, count }) : m.plot_title({ number }),
      text: m.plot_intro({ length: metres(view.length), width: shortCm(view.width) })
    };
  });

  const plotter = $derived(output.format === 'plotter');
</script>

<div class="flex min-w-0 flex-col gap-4 py-5 pr-7 pl-8 max-lg:px-4" aria-busy={output.preparing}>
  <OutputHead title={head.title} text={head.text} />
  {#if ready?.view.sheets}
    <SheetPreview {order} {ready} sheets={ready.view.sheets} />
  {:else if ready && plot}
    <PlotPreview {plot} />
  {:else if chosen}
    <Preparing {order} marker={chosen} />
  {/if}
</div>
<aside
  class="flex flex-col gap-4 bg-table pt-5 pr-8 pl-6 max-lg:px-4 [&_input]:scroll-mb-[230px]"
  aria-label={m.format_question()}
>
  <FormatChoice marker={chosen} />
  <MarkerChoice {offered} chosen={chosen?.marker} />
  {#if plotter && chosen}<PlotterForm {order} marker={chosen} />{/if}
  <div class="mt-auto flex flex-col gap-3 border-t border-rule bg-table pt-3 pb-5 lg:sticky lg:bottom-0">
    <SaveState />
    <p class="text-note">{plotter ? m.plot_note() : m.print_note()}</p>
    {#if output.failure && !ready && !output.preparing}
      <button
        type="button"
        class="button button-main"
        onclick={() => {
          if (request) void output.prepare(request);
        }}>{m.retry()}</button
      >
    {:else}
      <button
        type="button"
        class="button button-main"
        disabled={!ready}
        onclick={() => {
          if (chosen) void output.saveMarker(fileName(order, chosen, output.format));
        }}>{!ready ? m.file_preparing() : plotter ? m.save_plot() : m.save_pdf()}</button
      >
    {/if}
  </div>
</aside>
