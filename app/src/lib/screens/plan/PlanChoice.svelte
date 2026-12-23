<script lang="ts">
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import type { PlansView } from '#lib/bindings/PlansView.js';
  import type { PlanView } from '#lib/bindings/PlanView.js';
  import { commands } from '#lib/api/commands.js';
  import { metres } from '#lib/i18n/format.js';
  import { strengthsOf, total, type Strength } from '#lib/model/plans.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';

  let { order, plans }: { order: OrderView; plans: PlansView } = $props();

  const strengths = $derived(strengthsOf(plans.plans));

  function title(strength: Strength | undefined): string {
    switch (strength) {
      case 'only':
        return m.plan_only();
      case 'cloth':
        return m.plan_least_cloth();
      case 'lays':
        return m.plan_fewest_lays();
      case 'low':
        return m.plan_lowest();
      default:
        return m.plan_between();
    }
  }

  /** The difference to the first plan, which is the best one overall. */
  function compare(plan: PlanView): string {
    const [first] = plans.plans;
    const words: string[] = [];
    if (first && plan !== first) {
      const cloth = first.cloth - plan.cloth;
      if (Math.abs(cloth) >= 50) {
        const length = metres(Math.abs(cloth), 1);
        words.push(cloth > 0 ? m.plan_less_cloth({ length }) : m.plan_more_cloth({ length }));
      }
      const lays = plan.lays.length - first.lays.length;
      if (lays !== 0) {
        words.push(lays > 0 ? m.plan_more_lays({ count: lays }) : m.plan_fewer_lays({ count: -lays }));
      }
    }
    words.push(m.plan_highest({ count: plan.highest }));
    const surplus = total(plan.garments) - total(order.order);
    if (!plans.outdated && surplus !== 0) {
      words.push(surplus > 0 ? m.surplus({ count: surplus }) : m.shortage({ count: -surplus }));
    }
    return `${words.join('. ')}.`;
  }
</script>

<fieldset class="flex flex-col gap-3">
  <legend class="mb-3 text-section font-extrabold">{m.plan_question()}</legend>
  {#each plans.plans as plan, i (i)}
    <label class="choice grid grid-cols-[28px_1fr] gap-3 px-4 py-3.5">
      <input
        type="radio"
        name="plan"
        checked={plans.chosen === i}
        onchange={() => void workspace.changeOrTell(() => commands.choosePlan(i))}
      />
      <span>
        <span class="flex items-baseline justify-between gap-2">
          <span class="text-[21px] font-extrabold">{title(strengths[i])}</span>
          <span class="font-condensed text-[30px] leading-8 font-extrabold whitespace-nowrap">
            {metres(plan.cloth, 1)}
          </span>
        </span>
        <span class="block font-bold">{m.tab_plan({ lays: plan.lays.length, plies: plan.plies })}</span>
        <span class="block text-note">{compare(plan)}</span>
      </span>
    </label>
  {/each}
</fieldset>
