<script lang="ts">
  import { untrack } from 'svelte';
  import { commands } from '#lib/api/commands.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { decisionTitle } from '#lib/i18n/decisionText.js';
  import type { Decision, PieceDecision } from '#lib/model/decisions.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import PieceDrawing from '#lib/ui/PieceDrawing.svelte';
  import Stepper from '#lib/ui/Stepper.svelte';
  import LeaveOut from './LeaveOut.svelte';
  import QuestionLayout from './QuestionLayout.svelte';
  import SizeScope from './SizeScope.svelte';
  import { shapesOf } from './pieces';

  interface Props {
    decisions: readonly Decision[];
    reopen: (decision: Decision) => Promise<void>;
    done: () => void;
    order: OrderView;
    decision: PieceDecision;
  }

  let { decisions, reopen, done, order, decision }: Props = $props();

  const MOST = 100;
  let drawn = $state(1);
  let mirrored = $state(0);
  let chosen: readonly number[] = $state.raw(untrack(() => decision.pieces));

  const shapes = $derived(shapesOf(order, workspace.drawings, decision.pieces));
  const total = $derived(drawn + mirrored);
</script>

<QuestionLayout
  {decisions}
  current={decision.key}
  reason={m.quantity_reason()}
  title={m.quantity_title({ piece: decisionTitle(decision) })}
  intro={m.quantity_intro()}
  action={m.quantity_confirm({ count: total })}
  ready={total >= 1 && total <= MOST && chosen.length > 0}
  confirm={async () => {
    const answer = { kind: 'quantity', as_drawn: drawn, mirrored } as const;
    const failure = await workspace.change(() => commands.answerQuestion(chosen, 'quantity', answer));
    if (failure === null) done();
    return failure;
  }}
  {reopen}
>
  {#snippet picture()}
    <div class="grid grid-cols-2 gap-6 p-8">
      {#each [false, true] as flip (flip)}
        {const count = $derived(flip ? mirrored : drawn)}
        <div class={['flex flex-col items-center gap-3 text-center', count === 0 && 'text-ink-soft']}>
          <div class={[count === 0 && 'opacity-60']}><PieceDrawing layers={shapes} width={320} height={280} stroke={3} filled={count > 0} mirrored={flip} /></div>
          <span class="font-condensed text-figure font-extrabold">× {count}</span>
          <span class="font-bold">{flip ? m.quantity_mirrored() : m.quantity_drawn()}</span>
        </div>
      {/each}
    </div>
  {/snippet}
  <SizeScope
    {shapes}
    {chosen}
    choose={(pieces) => {
      chosen = pieces;
    }}
  />
  <div class="flex flex-wrap gap-8">
    <Stepper label={m.quantity_drawn()} bind:value={drawn} max={MOST} />
    <Stepper label={m.quantity_mirrored()} bind:value={mirrored} max={MOST} />
  </div>
  <p class="text-note" role="status">{m.quantity_total({ count: total })}</p>
  <LeaveOut pieces={chosen} question="quantity" {done} />
</QuestionLayout>
