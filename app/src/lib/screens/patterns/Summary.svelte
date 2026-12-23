<script lang="ts">
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { short } from '#lib/i18n/format.js';
  import type { Decision } from '#lib/model/decisions.js';
  import { groupPieces } from '#lib/model/pieces.js';
  import { baseSize } from '#lib/model/sizes.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import Figure from '#lib/ui/Figure.svelte';
  import { focusHeading } from '#lib/ui/focus.js';
  import Icon from '#lib/ui/Icon.svelte';
  import SizeKey from '#lib/ui/SizeKey.svelte';
  import PieceRow from './PieceRow.svelte';
  import ReadingNotes from './ReadingNotes.svelte';

  interface Props {
    order: OrderView;
    decisions: readonly Decision[];
    reopen: (decision: Decision) => Promise<void>;
  }

  let { order, decisions, reopen }: Props = $props();

  const groups = $derived(groupPieces(order));
  const sizes = $derived(order.sizes.filter((size) => size !== ''));
  const base = $derived(baseSize(sizes));
  const included = $derived(order.pieces.filter((piece) => piece.included).length);
  const outside = $derived(order.left_out.length + order.pieces.length - included);
  const decided = $derived(
    order.pieces.filter((piece) => piece.included && piece.answered.length > 0).length
  );
</script>

<main class="grid flex-1 grid-cols-[minmax(0,1fr)_minmax(360px,34.7%)] max-lg:grid-cols-1">
  <div class="flex min-w-0 flex-col gap-4 py-6 pr-7 pl-8 max-lg:px-4">
    <div class="flex flex-col gap-2.5">
      <div class="flex flex-wrap items-baseline justify-between gap-x-5">
        <h1 {@attach focusHeading} class="text-title font-extrabold">
          {outside > 0
            ? m.summary_title_outside({ count: included, outside })
            : m.summary_title({ count: included })}
        </h1>
        <p class="text-ink-soft">{m.summary_note()}</p>
      </div>
      {#if sizes.length > 0}
        <div class="flex flex-wrap gap-x-4 gap-y-1">
          {#each sizes as size (size)}<SizeKey {size} sizes={order.sizes} />{/each}
        </div>
      {/if}
    </div>
    <table class="w-full border-collapse">
      <thead>
        <tr class="border-b-3 border-ink text-left text-note">
          <th scope="col" class="w-[19%] pr-2.5 pb-2 font-bold">{m.column_piece()}</th>
          <th scope="col" class="w-[19%] px-2.5 pb-2 font-bold">{m.column_name()}</th>
          <th scope="col" class="w-[14%] px-2.5 pb-2 font-bold">{m.column_copies()}</th>
          <th scope="col" class="px-2.5 pb-2 font-bold whitespace-nowrap">
            {base === null ? m.column_extent() : m.column_extent_of({ size: base })}
          </th>
          <th scope="col" class="px-2.5 pb-2 font-bold">{m.column_rules()}</th>
          <th scope="col" class="pb-2"><span class="sr-only">{m.column_change()}</span></th>
        </tr>
      </thead>
      {#each groups as group (group.key)}
        <PieceRow {order} {group} />
      {/each}
    </table>
  </div>
  <aside class="flex flex-col bg-table py-6 pr-8 pl-6.5 max-lg:px-4" aria-labelledby="reading">
    <h2 id="reading" class="text-section font-extrabold">{m.reading_title()}</h2>
    <dl class="mt-3 mb-4 flex gap-6.5">
      <Figure label={m.reading_fine()} value={short(included - decided)} />
      <Figure label={m.reading_decided()} value={short(decided)} />
      <Figure label={m.reading_outside()} value={short(outside)} />
    </dl>
    <ReadingNotes {order} {decisions} {reopen} />
    <button
      type="button"
      class="button button-main mt-auto"
      onclick={() => {
        workspace.step = 'cloth';
      }}
    >
      {m.go_to_cloth()}<Icon name="forward" />
    </button>
  </aside>
</main>
