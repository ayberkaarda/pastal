<script lang="ts">
  import { onMount } from 'svelte';
  import { commands } from '#lib/api/commands.js';
  import { toFailure, type CommandFailure } from '#lib/api/errors.js';
  import type { CheckpointView } from '#lib/bindings/CheckpointView.js';
  import type { OrderCard } from '#lib/bindings/OrderCard.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { prepareShapes, sceneOf, type Scene } from '#lib/editor/scene.js';
  import { errorText } from '#lib/i18n/errorText.js';
  import { moment } from '#lib/i18n/format.js';
  import { markersOf } from '#lib/model/plans.js';
  import { m } from '#lib/paraglide/messages.js';
  import { STEP_OF, workspace } from '#lib/state/workspace.svelte.js';
  import Icon from '#lib/ui/Icon.svelte';
  import MarkerThumb from '#lib/ui/MarkerThumb.svelte';

  let { card }: { card: OrderCard } = $props();

  let order: OrderView | null = $state.raw(null);
  let checkpoints: readonly CheckpointView[] = $state.raw([]);
  let scene: Scene | null = $state.raw(null);
  let failure: CommandFailure | null = $state.raw(null);
  let busy = $state(false);

  const latest = $derived(checkpoints[0] ?? null);
  const older = $derived(checkpoints.slice(1, 6));

  onMount(() => {
    void look();
  });

  /** The order has to be open to look into it. It counts as interrupted until it is closed. */
  async function look(): Promise<void> {
    try {
      const opened = await workspace.inTurn(() => commands.openOrder(card.id));
      order = opened;
      checkpoints = await commands.listCheckpoints();
      // Opening saved what was still in memory, so the list may tell an older state.
      workspace.cards = await commands.listOrders();
      const [marker] = markersOf(opened.plans?.plans[opened.plans.chosen]);
      if (marker === undefined || opened.plans?.outdated) return;
      const [view, shapes] = [await commands.getMarker(marker), await commands.getMarkerShapes(marker)];
      scene = sceneOf(view, prepareShapes(shapes, opened.sizes), opened.cloth);
    } catch (reason) {
      failure = toFailure(reason);
    }
  }

  async function goOn(): Promise<void> {
    if (order) await workspace.enter(order, STEP_OF[order.stage]);
  }

  async function goBack(checkpoint: CheckpointView): Promise<void> {
    busy = true;
    try {
      const earlier = await workspace.inTurn(() => commands.restoreCheckpoint(checkpoint.id));
      await workspace.enter(earlier, STEP_OF[earlier.stage]);
    } catch (reason) {
      failure = toFailure(reason);
      busy = false;
    }
  }
</script>

<section
  class="grid items-center gap-9 bg-marker px-8 py-6 max-lg:grid-cols-1 max-lg:px-4 {scene
    ? 'grid-cols-[minmax(0,1.05fr)_minmax(0,1fr)]'
    : 'grid-cols-1'}"
  aria-labelledby="recovery"
>
  {#if scene}
    <div class="border-3 border-ink bg-cloth">
      <MarkerThumb {scene} length={scene.length} maxHeight={230} ruler={false} label={m.recovery_picture()} />
    </div>
  {/if}
  <div>
    <h2 id="recovery" class="font-condensed text-[46px] leading-[48px] font-extrabold">
      {m.recovery_title()}
    </h2>
    <p class="mt-2.5 mb-4 text-lead">
      {m.recovery_text({ name: card.name, time: moment(card.saved_at) })}
      {card.placed > 0
        ? card.violations > 0
          ? m.recovery_marker_broken({ placed: card.placed, count: card.violations })
          : m.recovery_marker({ placed: card.placed })
        : m.recovery_decisions()}
    </p>
    {#if failure}
      <p class="mb-4 font-bold" role="alert">{errorText(failure)}</p>
    {/if}
    <div class="flex flex-wrap gap-3">
      <button type="button" class="button button-main" disabled={!order || busy} onclick={() => void goOn()}>
        {m.recovery_continue({ time: moment(card.saved_at) })}<Icon name="forward" />
      </button>
      {#if latest}
        <button
          type="button"
          class="button button-clear min-h-[56px]"
          disabled={busy}
          onclick={() => void goBack(latest)}
        >
          <Icon name="undo" />{m.recovery_back({ time: moment(latest.saved_at) })}
        </button>
      {/if}
    </div>
    {#if older.length > 0}
      <details class="mt-3">
        <summary class="font-semibold">{m.recovery_older()}</summary>
        <ul class="mt-2 flex flex-wrap gap-2">
          {#each older as checkpoint (checkpoint.id)}
            <li>
              <button
                type="button"
                class="button button-short button-clear"
                disabled={busy}
                onclick={() => void goBack(checkpoint)}
              >
                {moment(checkpoint.saved_at)}
              </button>
            </li>
          {/each}
        </ul>
      </details>
    {/if}
  </div>
</section>
