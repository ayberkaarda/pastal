<script lang="ts">
  import { untrack } from 'svelte';
  import { commands } from '#lib/api/commands.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { decisionTitle } from '#lib/i18n/decisionText.js';
  import { degrees, list } from '#lib/i18n/format.js';
  import type { Decision, PieceDecision } from '#lib/model/decisions.js';
  import { boundsOf, union, type Point } from '#lib/model/geometry.js';
  import { alongAngle, angleThrough, lineAngle } from '#lib/model/grain.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import NumberField from '#lib/ui/NumberField.svelte';
  import GrainPicture from './GrainPicture.svelte';
  import LeaveOut from './LeaveOut.svelte';
  import QuestionLayout from './QuestionLayout.svelte';
  import SizeScope from './SizeScope.svelte';
  import { shapesOf, siblingsOf } from './pieces';

  interface Props {
    decisions: readonly Decision[];
    reopen: (decision: Decision) => Promise<void>;
    done: () => void;
    order: OrderView;
    decision: PieceDecision;
  }

  let { decisions, reopen, done, order, decision }: Props = $props();

  type Way = 'along' | 'across' | 'drawn';
  let way = $state<Way>('along');
  let drawn: number | null = $state(null);
  let points: readonly Point[] = $state.raw([]);
  let chosen: readonly number[] = $state.raw(untrack(() => decision.pieces));

  const shapes = $derived(shapesOf(order, workspace.drawings, decision.pieces));
  const siblings = $derived(shapesOf(order, workspace.drawings, siblingsOf(order, decision.pieces)));
  const along = $derived(alongAngle(union(shapes.map(({ shape }) => boundsOf(shape.outline)))));
  const angle = $derived(way === 'drawn' ? drawn : lineAngle(way === 'along' ? along : along + 90));

  const WAYS = $derived([
    { way: 'along', title: m.grain_along(), text: m.grain_along_text(), turn: along },
    { way: 'across', title: m.grain_across(), text: m.grain_across_text(), turn: along + 90 },
    { way: 'drawn', title: m.grain_drawn(), text: m.grain_drawn_text(), turn: 32 }
  ] as const);

  function pick(point: Point): void {
    const [first, second] = points;
    points = first && !second ? [first, point] : [point];
    const [a, b] = points;
    drawn = a && b ? angleThrough(a, b) : null;
  }
</script>

<QuestionLayout
  {decisions}
  current={decision.key}
  reason={m.grain_reason()}
  title={m.grain_title({ piece: decisionTitle(decision) })}
  intro={siblings.length > 0
    ? m.grain_intro_siblings({ sizes: list(siblings.map(({ size }) => size ?? '')) })
    : m.grain_intro()}
  action={m.grain_confirm()}
  ready={angle !== null && chosen.length > 0}
  confirm={async () => {
    if (angle === null) return null;
    const answer = { kind: 'grain', degrees: angle } as const;
    const failure = await workspace.change(() => commands.answerQuestion(chosen, 'grain', answer));
    if (failure === null) done();
    return failure;
  }}
  {reopen}
>
  {#snippet picture()}
    <GrainPicture
      label={m.grain_picture({ piece: decisionTitle(decision) })}
      {shapes}
      {siblings}
      {angle}
      points={way === 'drawn' ? points : null}
      {pick}
    />
  {/snippet}
  <SizeScope
    {shapes}
    {chosen}
    choose={(pieces) => {
      chosen = pieces;
    }}
  />
  <fieldset class="grid gap-2.5">
    <legend class="sr-only">{m.grain_legend()}</legend>
    {#each WAYS as option (option.way)}
      <label class="choice grid min-h-[84px] grid-cols-[28px_1fr_60px] items-center gap-3.5 px-4 py-2.5">
        <input type="radio" name="grain" value={option.way} bind:group={way} />
        <span>
          <span class="block text-[21px] leading-[25px] font-extrabold">{option.title}</span>
          <span class="block text-note">{option.text}</span>
        </span>
        <svg aria-hidden="true" width="60" height="60" viewBox="-30 -30 60 60">
          <path
            d={option.way === 'drawn' ? 'M-25 0H25' : 'M-27 0H27M-17-9L-27 0l10 9M17-9L27 0l-10 9'}
            transform="rotate({-option.turn})"
            fill="none"
            stroke="#15233B"
            stroke-width="4"
          />
        </svg>
      </label>
    {/each}
  </fieldset>
  {#if way === 'drawn'}
    <div class="max-w-[260px]">
      <NumberField
        label={m.grain_angle()}
        value={drawn ?? 0}
        unit="°"
        hint={drawn === null ? m.grain_angle_hint() : m.grain_angle_is({ angle: degrees(drawn) })}
        commit={(value) => {
          drawn = Math.round(lineAngle(value) * 1000) / 1000;
          points = [];
          return Promise.resolve(null);
        }}
      />
    </div>
  {/if}
  <LeaveOut pieces={chosen} question="grain" {done} />
</QuestionLayout>
