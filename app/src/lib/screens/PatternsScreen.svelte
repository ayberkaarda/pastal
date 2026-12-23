<script lang="ts">
  import { commands } from '#lib/api/commands.js';
  import { decisionsOf, type Decision } from '#lib/model/decisions.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import GapQuestion from './patterns/GapQuestion.svelte';
  import GrainQuestion from './patterns/GrainQuestion.svelte';
  import LayerQuestion from './patterns/LayerQuestion.svelte';
  import QuantityQuestion from './patterns/QuantityQuestion.svelte';
  import Summary from './patterns/Summary.svelte';
  import UnitQuestion from './patterns/UnitQuestion.svelte';
  import { choicesOf } from './patterns/units';

  let { order }: { order: OrderView } = $props();

  /** The question that was opened again. */
  let wanted: string | null = $state(null);

  const decisions = $derived(decisionsOf(order));
  const current: Decision | null = $derived(
    decisions.find((decision) => decision.key === wanted && (decision.open || !isPiece(decision))) ??
      decisions.find((decision) => decision.open) ??
      null
  );

  function isPiece(decision: Decision): boolean {
    return decision.kind !== 'unit' && decision.kind !== 'layer';
  }

  /** Asks a question again. Answers about pieces have to be taken back for it. */
  async function reopen(decision: Decision): Promise<void> {
    if (decision.kind === 'unit' || decision.kind === 'layer') {
      wanted = decision.key;
      return;
    }
    const { pieces, kind } = decision;
    if (await workspace.changeOrTell(() => commands.takeAnswerBack(pieces, kind))) {
      wanted = decision.key;
    }
  }

  function done(): void {
    wanted = null;
  }
</script>

{#if current === null}
  <Summary {order} {decisions} {reopen} />
{:else}
  {#key `${current.key} ${order.drawings}`}
    {const shared = $derived({ decisions, reopen, done })}
    {#if current.kind === 'unit'}
      <UnitQuestion
        {...shared}
        {...choicesOf(order, workspace.drawings, current.unit)}
        confirm={(unit) => workspace.change(() => commands.setUnit(unit))}
      />
    {:else if current.kind === 'layer'}
      <LayerQuestion {...shared} decision={current} />
    {:else if current.kind === 'grain'}
      <GrainQuestion {...shared} {order} decision={current} />
    {:else if current.kind === 'gap'}
      <GapQuestion {...shared} {order} decision={current} />
    {:else}
      <QuantityQuestion {...shared} {order} decision={current} />
    {/if}
  {/key}
{/if}
