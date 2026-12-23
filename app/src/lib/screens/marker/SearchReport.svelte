<script lang="ts">
  import type { MarkerView } from '#lib/bindings/MarkerView.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { errorText } from '#lib/i18n/errorText.js';
  import { clock, cm } from '#lib/i18n/format.js';
  import { m } from '#lib/paraglide/messages.js';
  import { jobs } from '#lib/state/jobs.svelte.js';

  let { order, view }: { order: OrderView; view: MarkerView } = $props();

  const outcome = $derived(jobs.outcome?.marker === view.marker ? jobs.outcome : null);

  const origin = $derived.by((): string => {
    const { run } = view;
    if (run === null) return m.run_by_hand();
    return run.reproducible
      ? m.run_repeatable({ seed: run.seed })
      : m.run_timed({ time: clock(run.seconds) });
  });
</script>

<div class="flex flex-col gap-1.5 text-note" role="status">
  {#if outcome?.failure}
    <p class="rounded-control bg-paper p-2.5 font-bold">{errorText(outcome.failure, order.pieces)}</p>
  {:else if outcome}
    <p class="text-body font-bold">
      {outcome.saved >= 0.5 ? m.search_saved({ length: cm(outcome.saved) }) : m.search_nothing()}
    </p>
  {/if}
  <p>{origin}</p>
</div>
