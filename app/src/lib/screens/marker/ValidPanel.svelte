<script lang="ts">
  import { commands } from '#lib/api/commands.js';
  import { toFailure } from '#lib/api/errors.js';
  import type { CheckView } from '#lib/bindings/CheckView.js';
  import type { MarkerView } from '#lib/bindings/MarkerView.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { cm, degrees, millimetres } from '#lib/i18n/format.js';
  import { readinessOf } from '#lib/model/plans.js';
  import { m } from '#lib/paraglide/messages.js';
  import { jobs } from '#lib/state/jobs.svelte.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import Icon from '#lib/ui/Icon.svelte';
  import StatusIcon from '#lib/ui/StatusIcon.svelte';
  import SearchOptions from './SearchOptions.svelte';
  import SearchReport from './SearchReport.svelte';

  let { order, view }: { order: OrderView; view: MarkerView } = $props();

  const ready = $derived(readinessOf(order, jobs.search !== null).kind === 'ready');
  let check: CheckView | null = $state.raw(null);

  $effect(() => {
    const { marker } = view;
    let current = true;
    commands.validateMarker(marker).then(
      (result) => {
        if (current) check = result;
      },
      (reason: unknown) => {
        if (current) workspace.failure = toFailure(reason);
      }
    );
    return () => {
      current = false;
    };
  });

  const evidence = $derived.by((): readonly { title: string; text: string }[] => {
    if (!check) return [];
    return [
      {
        title: m.valid_inside(),
        text: m.valid_inside_text({ lower: cm(check.margin_lower), upper: cm(check.margin_upper) })
      },
      {
        title: m.valid_gap(),
        text:
          check.smallest_gap === null
            ? m.valid_gap_far()
            : m.valid_gap_text({
                gap: millimetres(check.smallest_gap, 1),
                min: millimetres(check.required_gap)
              })
      },
      {
        title: m.valid_grain(),
        text:
          check.largest_tilt > 0
            ? m.valid_grain_text({ angle: degrees(check.largest_tilt, 2) })
            : m.valid_grain_exact()
      },
      {
        title: m.valid_count(),
        text: m.valid_count_text({ placed: check.placed, needed: check.needed })
      },
      {
        title: m.valid_pattern(),
        text: check.matched > 0 ? m.valid_pattern_text({ count: check.matched }) : m.valid_pattern_plain()
      },
      {
        title: m.valid_flaws(),
        text: check.flaws > 0 ? m.valid_flaws_text({ count: check.flaws }) : m.valid_flaws_none()
      }
    ];
  });
</script>

<div class="mt-3.5 grid grid-cols-[minmax(0,1fr)_420px] bg-table max-lg:grid-cols-1">
  <section class="py-4 pr-7 pl-8 max-lg:px-4" aria-labelledby="evidence">
    <h2 id="evidence" class="mb-2 text-section font-extrabold">
      {check ? m.valid_title() : m.valid_checking()}
    </h2>
    <ul class="grid grid-cols-3 gap-x-6 max-lg:grid-cols-2 max-sm:grid-cols-1">
      {#each evidence as { title, text } (title)}
        <li class="border-t border-rule py-2.5">
          <span class="flex items-center gap-2 text-[19px] font-bold"><StatusIcon status="good" />{title}</span>
          <span class="ml-8 block text-note leading-[21px]">{text}</span>
        </li>
      {/each}
    </ul>
  </section>
  <section class="flex flex-col gap-2 bg-table-deep py-4 pr-8 pl-6 max-lg:px-4" aria-labelledby="next">
    <h2 id="next" class="text-section font-extrabold">{m.shorten_title()}</h2>
    <SearchReport {order} {view} />
    <div class="mt-auto grid gap-2 pt-1">
      <SearchOptions {view} label={m.search_start()} main />
      <button
        type="button"
        class="button"
        onclick={() => {
          jobs.editing = view.marker;
        }}>{m.edit_by_hand()}</button
      >
      {#if ready}
        <button
          type="button"
          class="button"
          onclick={() => {
            workspace.step = 'output';
          }}><Icon name="printer" />{m.go_to_output()}</button
        >
      {/if}
    </div>
  </section>
</div>
