<script lang="ts">
  import type { MarkerView } from '#lib/bindings/MarkerView.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { clock, fixed, percent } from '#lib/i18n/format.js';
  import { m } from '#lib/paraglide/messages.js';
  import Figure from '#lib/ui/Figure.svelte';
  import { focusHeading } from '#lib/ui/focus.js';
  import Icon from '#lib/ui/Icon.svelte';
  import SizeKey from '#lib/ui/SizeKey.svelte';

  interface Props {
    order: OrderView;
    view: MarkerView;
    title: string;
    length: number;
    efficiency: number;
    /** Seconds that a running search has left. */
    remaining: number;
    /** All markers of the plan, and which of them break a rule. */
    all: readonly { readonly marker: number; readonly broken: boolean }[];
    choose: (marker: number) => void;
    /** Another marker cannot be shown meanwhile. */
    searching: boolean;
    zoom: (factor: number) => void;
    fit: () => void;
  }

  let {
    order,
    view,
    title,
    length,
    efficiency,
    remaining,
    all,
    choose,
    searching,
    zoom,
    fit
  }: Props = $props();

  const plan = $derived(order.plans?.plans[order.plans.chosen]);
  const plies = $derived(
    (plan?.lays ?? [])
      .filter((lay) => lay.marker === view.marker)
      .reduce((sum, lay) => sum + lay.plies.reduce((part, ply) => part + ply.plies, 0), 0)
  );
  const locked = $derived(view.placements.filter((placement) => placement.locked).length);
</script>

<div class="flex items-end justify-between gap-6 px-8 pt-3.5 max-xl:gap-4 pb-2 max-lg:flex-wrap max-lg:px-4">
  <div class="min-w-0">
    <h1 {@attach focusHeading} class="truncate text-title font-extrabold">{title}</h1>
    <div class="mt-1 flex flex-wrap items-center gap-x-4 gap-y-1">
      {#each view.ratio as { size } (size)}
        {#if size !== ''}<SizeKey {size} sizes={order.sizes} />{/if}
      {/each}
      <span class="font-medium">
        {m.marker_counts({ pieces: view.placements.length, plies })}{locked > 0
          ? `, ${m.marker_locked({ count: locked })}`
          : ''}
      </span>
    </div>
  </div>
  <div class="flex flex-1 items-center justify-end gap-2 pb-0.5 max-lg:flex-wrap max-xl:gap-1.5">
    {#if all.length > 1}
      <div class="mr-4 max-xl:mr-1 flex flex-wrap items-center gap-1.5" role="group" aria-label={m.marker_choose()}>
        {#each all as { marker, broken }, i (marker)}
          <button
            type="button"
            class="button button-tool relative w-auto min-w-[44px] px-3 {marker === view.marker
              ? 'bg-ink! text-white!'
              : ''}"
            aria-pressed={marker === view.marker}
            aria-label="{m.marker_number({ number: i + 1 })}{broken ? `, ${m.marker_broken_short()}` : ''}"
            disabled={searching && marker !== view.marker}
            onclick={() => {
              choose(marker);
            }}>{i + 1}{broken ? ' !' : ''}</button
          >
        {/each}
      </div>
    {/if}
    <button type="button" class="button button-tool" aria-label={m.zoom_out()} title={m.zoom_out()} onclick={() => { zoom(0.8); }}><Icon name="minus" size={20} /></button>
    <button type="button" class="button button-tool" aria-label={m.zoom_in()} title={m.zoom_in()} onclick={() => { zoom(1.25); }}><Icon name="plus" size={20} /></button>
    <button type="button" class="button button-tool" aria-label={m.zoom_whole()} title={m.zoom_whole()} onclick={fit}><Icon name="whole" size={20} /></button>
  </div>
  <dl class="flex gap-8 max-xl:gap-6">
    <Figure label={m.figure_efficiency()} value={percent(efficiency)} />
    <Figure label={m.figure_length()} value={fixed(length / 1000, 2)} unit="m" />
    <Figure
      label={m.figure_remaining()}
      value={clock(remaining)}
      unit={m.minutes_unit()}
      minor={!searching}
    />
  </dl>
</div>
