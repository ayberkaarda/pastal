<script lang="ts">
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { errorText } from '#lib/i18n/errorText.js';
  import { cm, fixed, limit, metres, short } from '#lib/i18n/format.js';
  import { total } from '#lib/model/plans.js';
  import { quantityAt } from '#lib/model/table.js';
  import { m } from '#lib/paraglide/messages.js';
  import { jobs } from '#lib/state/jobs.svelte.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import Figure from '#lib/ui/Figure.svelte';
  import { focusHeading } from '#lib/ui/focus.js';
  import Icon from '#lib/ui/Icon.svelte';
  import StatusIcon from '#lib/ui/StatusIcon.svelte';
  import LayRow from './plan/LayRow.svelte';
  import OrderGrid from './plan/OrderGrid.svelte';
  import PlanChoice from './plan/PlanChoice.svelte';
  import RoomForm from './plan/RoomForm.svelte';

  let { order }: { order: OrderView } = $props();

  const plans = $derived(order.plans);
  const plan = $derived(plans?.plans[plans.chosen] ?? null);
  const current = $derived(plans !== null && !plans.outdated);
  const ordered = $derived(total(order.order));
  const cut = $derived(plan ? total(plan.garments) : 0);
  /** Garments cut beyond the order, by size and colour. */
  const differences = $derived(
    (plan?.garments ?? []).map(
      ({ colour, size, quantity }) => quantity - quantityAt(order.order, colour, size)
    )
  );
  const exact = $derived(differences.every((difference) => difference === 0));
  const extra = $derived(differences.reduce((sum, difference) => sum + Math.max(0, difference), 0));
  const stopped = $derived(jobs.planFailure?.code === 'cancelled');

  const title = $derived.by((): string => {
    if (plan && current) return m.plan_title({ garments: ordered, lays: plan.lays.length });
    return ordered > 0 ? m.plan_title_ordered({ garments: ordered }) : m.plan_title_empty();
  });

  const roomText = $derived(
    m.room_text({
      length: metres(order.room.max_length),
      plies: short(order.room.max_plies),
      loss: cm(order.room.end_loss)
    })
  );

  /** What the plans claim, no more than what was proven. */
  const proof = $derived.by((): string => {
    if (!plans) return '';
    const ratios = plans.all_ratios ? m.proof_all_ratios() : m.proof_some_ratios();
    const best = plans.proven ? m.proof_proven() : m.proof_not_proven();
    return `${ratios} ${m.proof_nested({ count: plans.nested })} ${best}`;
  });
</script>

<main class="grid flex-1 grid-cols-[minmax(0,1fr)_392px] max-lg:grid-cols-1">
  <div class="flex min-w-0 flex-col gap-7 py-5 pr-7 pl-8 max-lg:px-4">
    <div class="flex items-end justify-between gap-x-6 gap-y-3 max-sm:flex-wrap">
      <div>
        <h1 {@attach focusHeading} class="text-title font-extrabold">{title}</h1>
        <p class="font-medium text-ink-soft">
          {current && plan
            ? exact
              ? m.plan_intro_exact()
              : m.plan_intro({ extra, over: limit(order.room.over) })
            : m.plan_intro_empty()}
        </p>
      </div>
      {#if plan && current}
        <dl class="flex flex-none gap-8">
          <Figure label={m.figure_cloth()} value={fixed(plan.cloth / 1000, 1)} unit="m" />
          <Figure label={m.figure_cut()} value={short(cut)} unit={m.pieces_unit()} />
        </dl>
      {/if}
    </div>
    <OrderGrid {order} planned={current && plan ? plan.garments : null} />
    {#if plan && plans}
      {#each plan.lays as lay, i (`${plans.chosen} ${i}`)}
        <LayRow {order} {lay} number={i + 1} outdated={plans.outdated} />
      {/each}
    {/if}
  </div>
  <aside class="flex flex-col gap-4 bg-table pt-5 pr-8 pl-6 max-lg:px-4 [&_input]:scroll-mb-[220px]" aria-label={m.plan_aside()}>
    {#if plans}<PlanChoice {order} {plans} />{/if}
    {#if plans && current}
      <p class="text-note">{proof}</p>
      <details class="border-t border-rule pt-3">
        <summary class="text-note"><strong>{m.room_title()}:</strong> {roomText}</summary>
        <div class="pt-3"><RoomForm room={order.room} /></div>
      </details>
    {:else}
      <section class="flex flex-col gap-3" aria-labelledby="room">
        <h2 id="room" class="text-section font-extrabold">{m.room_title()}</h2>
        <RoomForm room={order.room} />
      </section>
    {/if}
    <!-- The next step stays in view beside a long list of lays. -->
    <div class="mt-auto flex flex-col gap-3 bg-table pt-3 pb-5 lg:sticky lg:bottom-0">
      {#if jobs.planFailure}
        <p
          class="flex items-start gap-2.5 rounded-control p-3 font-bold {stopped
            ? 'bg-paper'
            : 'bg-violation-soft text-violation'}"
          role="alert"
        >
          {#if !stopped}<StatusIcon status="broken" />{/if}
          {stopped ? m.plan_stopped() : errorText(jobs.planFailure, order.pieces)}
        </p>
      {/if}
      {#if jobs.tried !== null}
        <div role="status">
          <p class="text-section font-extrabold">{m.planning()}</p>
          <p class="text-note">{m.planning_tried({ count: jobs.tried })}</p>
        </div>
        <div class="working" aria-hidden="true"></div>
        <button type="button" class="button" onclick={() => void jobs.stop()}>
          <Icon name="stop" />{m.stop()}
        </button>
      {:else if plans && current}
        <button
          type="button"
          class="button button-main"
          onclick={() => {
            workspace.step = 'marker';
          }}
        >
          {m.go_to_marker()}<Icon name="forward" />
        </button>
      {:else}
        {#if plans}
          <p class="flex items-start gap-2.5 rounded-control bg-marker-soft p-3" role="status">
            <StatusIcon status="open" /><span>{m.plan_outdated()}</span>
          </p>
        {/if}
        <button
          type="button"
          class="button button-main"
          disabled={ordered === 0 || jobs.busy}
          onclick={() => void jobs.plan()}
        >
          {plans ? m.plan_again() : m.plan_make()}
        </button>
        {#if ordered === 0}<p class="text-note">{m.plan_needs_quantities()}</p>{/if}
      {/if}
    </div>
  </aside>
</main>
