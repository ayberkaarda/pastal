import type { OrderView } from '#lib/bindings/OrderView.js';
import type { PlanView } from '#lib/bindings/PlanView.js';
import type { Quantities } from '#lib/bindings/Quantities.js';

/** What a plan is better at than the others. */
export type Strength = 'only' | 'cloth' | 'lays' | 'low' | 'between';

const SAME_LENGTH = 0.5;

/**
 * Names every plan by what the numbers show. A strength is given to one plan
 * only, and to none if the others are just as good.
 */
export function strengthsOf(plans: readonly PlanView[]): Strength[] {
  if (plans.length === 1) return ['only'];
  const best = (value: (plan: PlanView) => number, tolerance: number): number | null => {
    const smallest = Math.min(...plans.map(value));
    const winners = plans.flatMap((plan, i) => (value(plan) <= smallest + tolerance ? [i] : []));
    return winners.length === 1 ? (winners[0] ?? null) : null;
  };
  const strengths: Strength[] = plans.map(() => 'between');
  const claims: [Strength, number | null][] = [
    ['low', best((plan) => plan.highest, 0)],
    ['lays', best((plan) => plan.lays.length, 0)],
    ['cloth', best((plan) => plan.cloth, SAME_LENGTH)]
  ];
  for (const [strength, winner] of claims) {
    if (winner !== null) strengths[winner] = strength;
  }
  return strengths;
}

export function total(lines: readonly Quantities[]): number {
  return lines.reduce((sum, line) => sum + line.quantity, 0);
}

/** The numbers of the markers of a plan, without repetitions. */
export function markersOf(plan: PlanView | undefined): number[] {
  return [...new Set(plan?.lays.map((lay) => lay.marker))];
}

/** Whether files can be made from the markers of an order, or what is missing. */
export type Readiness =
  | { readonly kind: 'patterns' | 'plan' | 'outdated' | 'searching' }
  | { readonly kind: 'broken'; readonly count: number }
  | { readonly kind: 'ready'; readonly all: number; readonly done: number };

export function readinessOf(
  order: Pick<OrderView, 'open_questions' | 'plans'> | null,
  searching: boolean
): Readiness {
  if (!order || order.open_questions > 0) return { kind: 'patterns' };
  const plan = order.plans?.plans[order.plans.chosen];
  if (!order.plans || !plan) return { kind: 'plan' };
  if (order.plans.outdated) return { kind: 'outdated' };
  if (searching) return { kind: 'searching' };
  const count = (lays: PlanView['lays']): number => new Set(lays.map((lay) => lay.marker)).size;
  const broken = count(plan.lays.filter((lay) => lay.violations > 0));
  if (broken > 0) return { kind: 'broken', count: broken };
  return { kind: 'ready', all: count(plan.lays), done: count(plan.lays.filter((lay) => lay.exported)) };
}
