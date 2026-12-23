<script lang="ts">
  import type { OrderCard } from '#lib/bindings/OrderCard.js';
  import { CommandFailure } from '#lib/api/errors.js';
  import { errorText } from '#lib/i18n/errorText.js';
  import { day, short } from '#lib/i18n/format.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import StatusIcon, { type Status } from '#lib/ui/StatusIcon.svelte';

  let { cards }: { cards: readonly OrderCard[] } = $props();

  function statusOf(card: OrderCard): { icon: Status; text: string } {
    if (card.problem !== null) {
      const failure = new CommandFailure({ code: card.problem, message_key: '', details: {} });
      return { icon: 'broken', text: errorText(failure) };
    }
    switch (card.stage) {
      case 'patterns':
        return { icon: 'open', text: m.card_patterns({ count: card.open_questions }) };
      case 'cloth':
        return { icon: 'open', text: m.card_cloth() };
      case 'marker':
        return { icon: 'broken', text: m.card_marker({ count: card.violations }) };
      case 'ready':
        return { icon: 'good', text: card.exported ? m.exported() : m.card_ready() };
      default:
        return { icon: 'open', text: m.card_plan() };
    }
  }
</script>

{#if cards.length === 0}
  <p class="mt-4 border-t-3 border-ink py-5">{m.orders_empty()}</p>
{:else}
  <table class="mt-3 w-full border-collapse">
    <thead>
      <tr class="border-b-3 border-ink text-note">
        <th scope="col" class="w-[42%] pb-2.5 text-left font-bold">{m.column_order()}</th>
        <th scope="col" class="pr-10 pb-2.5 text-right font-bold">{m.column_garments()}</th>
        <th scope="col" class="pb-2.5 text-left font-bold">{m.column_status()}</th>
        <th scope="col" class="pr-3 pb-2.5 text-right font-bold">{m.column_date()}</th>
      </tr>
    </thead>
    <tbody>
      {#each cards as card (card.id)}
        {const status = $derived(statusOf(card))}
        <tr class="h-[84px] border-b border-rule">
          <th scope="row" class="py-2 text-left font-normal">
            {#if card.problem === null}
              <button
                type="button"
                class="link block max-w-full py-1 text-left break-words"
                onclick={() => void workspace.open(card.id)}
              >
                <span class="block text-[20px] leading-6 font-bold">{card.name}</span>
                <span class="block text-small">{card.file_name}</span>
              </button>
            {:else}
              <span class="block text-[20px] leading-6 font-bold">{m.card_broken()}</span>
              <span class="block text-small">{card.id}.pastal</span>
            {/if}
          </th>
          <td class="pr-10 text-right text-[20px] font-bold">
            {card.garments > 0 ? short(card.garments) : '–'}
          </td>
          <td class="py-2 pr-4">
            <span
              class={[
                'inline-flex items-center gap-2 font-bold',
                status.icon === 'broken' && 'text-violation'
              ]}
            >
              <StatusIcon status={status.icon} />{status.text}
            </span>
          </td>
          <td class="pr-3 text-right whitespace-nowrap">{day(card.saved_at)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}
