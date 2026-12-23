<script lang="ts">
  import { untrack } from 'svelte';
  import { commands } from '#lib/api/commands.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { decisionTitle } from '#lib/i18n/decisionText.js';
  import { millimetres } from '#lib/i18n/format.js';
  import type { Decision, PieceDecision } from '#lib/model/decisions.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import GapPicture from './GapPicture.svelte';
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

  let chosen: readonly number[] = $state.raw(untrack(() => decision.pieces));

  const shapes = $derived(shapesOf(order, workspace.drawings, decision.pieces));
  /** The widest gap, because it is the one that is most likely wrong. */
  const worst = $derived.by(() => {
    const gaps = shapes.flatMap((shape) => {
      const question = order.pieces[shape.index]?.open.find(({ kind }) => kind === 'gap');
      return question?.at ? [{ shape, at: question.at, gap: question.gap ?? 0 }] : [];
    });
    return gaps.sort((a, b) => b.gap - a.gap)[0] ?? null;
  });
  const gap = $derived(millimetres(worst?.gap ?? 0));
</script>

<QuestionLayout
  {decisions}
  current={decision.key}
  reason={m.gap_reason()}
  title={m.gap_title({ piece: decisionTitle(decision), gap })}
  intro={m.gap_intro()}
  action={m.gap_confirm()}
  ready={chosen.length > 0}
  confirm={async () => {
    const answer = { kind: 'gap_is_right' } as const;
    const failure = await workspace.change(() => commands.answerQuestion(chosen, 'gap', answer));
    if (failure === null) done();
    return failure;
  }}
  {reopen}
>
  {#snippet picture()}
    {#if worst}
      <GapPicture
        label={m.gap_picture({ piece: decisionTitle(decision), gap })}
        shape={worst.shape}
        at={worst.at}
        gap={worst.gap}
      />
    {/if}
  {/snippet}
  <SizeScope
    {shapes}
    {chosen}
    choose={(pieces) => {
      chosen = pieces;
    }}
  />
  <LeaveOut pieces={chosen} question="gap" {done} />
</QuestionLayout>
