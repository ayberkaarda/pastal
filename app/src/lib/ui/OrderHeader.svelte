<script lang="ts">
  import { clock, cm, moment } from '#lib/i18n/format.js';
  import { markersOf, readinessOf } from '#lib/model/plans.js';
  import { m } from '#lib/paraglide/messages.js';
  import { jobs } from '#lib/state/jobs.svelte.js';
  import { workspace, type Step } from '#lib/state/workspace.svelte.js';
  import Icon from './Icon.svelte';
  import LanguageSwitch from './LanguageSwitch.svelte';
  import OrderName from './OrderName.svelte';

  interface Tab {
    readonly step: Step;
    readonly title: string;
    readonly note: string;
    readonly enabled: boolean;
  }

  const order = $derived(workspace.order);
  const open = $derived(order?.open_questions ?? 1);
  const plan = $derived(order?.plans?.plans[order.plans.chosen]);

  const markerNote = $derived.by((): string => {
    const { search } = jobs;
    if (search) {
      const left = clock(Math.max(0, search.seconds - search.elapsed));
      return m.tab_marker_searching({ time: left });
    }
    if (open > 0) return m.tab_after_patterns();
    if (!order?.plans || !plan) return m.tab_after_plan();
    if (order.plans.outdated) return m.tab_outdated();
    const broken = new Set(plan.lays.filter((lay) => lay.violations > 0).map((lay) => lay.marker));
    const all = markersOf(plan).length;
    return broken.size > 0
      ? m.tab_marker_broken({ count: broken.size })
      : m.tab_marker_valid({ valid: all, all });
  });

  const planNote = $derived.by((): string => {
    if (jobs.tried !== null) return m.tab_planning();
    if (open > 0) return m.tab_after_patterns();
    if (!order?.plans || !plan) return m.tab_next();
    if (order.plans.outdated) return m.tab_outdated();
    return m.tab_plan({ lays: plan.lays.length, plies: plan.plies });
  });

  const readiness = $derived(readinessOf(order, jobs.search !== null));

  const outputNote = $derived.by((): string => {
    switch (readiness.kind) {
      case 'patterns':
        return m.tab_after_patterns();
      case 'plan':
        return m.tab_after_plan();
      case 'outdated':
        return m.tab_outdated();
      case 'searching':
        return m.tab_after_marker();
      case 'broken':
        return m.tab_marker_broken({ count: readiness.count });
      default:
        return readiness.done > 0
          ? m.tab_output_done({ done: readiness.done, all: readiness.all })
          : m.tab_output_ready({ count: readiness.all });
    }
  });

  const tabs: readonly Tab[] = $derived([
    {
      step: 'patterns',
      title: m.step_patterns(),
      note:
        open > 0
          ? order
            ? m.tab_open({ count: open })
            : m.tab_reading()
          : m.tab_pieces({ count: order?.pieces.filter((piece) => piece.included).length ?? 0 }),
      enabled: true
    },
    {
      step: 'cloth',
      title: m.step_cloth(),
      note:
        order && open === 0
          ? m.tab_cloth({ width: cm(order.cloth.width - 2 * order.cloth.selvedge, 0) })
          : m.tab_after_patterns(),
      enabled: open === 0
    },
    { step: 'plan', title: m.step_plan(), note: planNote, enabled: open === 0 },
    {
      step: 'marker',
      title: m.step_marker(),
      note: markerNote,
      enabled: open === 0 && plan !== undefined
    },
    {
      step: 'output',
      title: m.step_output(),
      note: outputNote,
      enabled: readiness.kind === 'ready'
    }
  ]);

  /** A failed save has its own notice, so nothing is claimed here. */
  const savedNote = $derived.by((): string => {
    const { saved } = workspace;
    if (!saved) return m.saved_always();
    return saved.error ? '' : m.saved_at({ time: moment(saved.at) });
  });
</script>

<header class="flex items-end gap-6 bg-table px-8 pt-2.5 max-lg:flex-wrap max-lg:gap-3 max-lg:px-4">
  <div class="min-w-0 flex-[0_1_290px] max-xl:basis-[150px] pb-1.5">
    <button
      type="button"
      class="block font-condensed text-[31px] leading-8 font-extrabold hover:text-focus"
      aria-label={m.home()}
      onclick={() => void workspace.leave()}>PASTAL</button
    >
    {#if order}
      <OrderName name={order.name} />
    {:else}
      <span class="block truncate text-small">{workspace.pending?.fileName ?? ''}</span>
    {/if}
  </div>
  <nav class="flex min-w-0 flex-[1_1_560px] gap-1.5 max-lg:order-3 max-lg:basis-full max-lg:flex-wrap" aria-label={m.steps()}>
    {#each tabs as { step, title, note, enabled } (step)}
      {const current = $derived(workspace.screen === 'unit' ? step === 'patterns' : workspace.step === step)}
      <button
        type="button"
        class={['tab', current && 'tab-current', step === 'output' && 'tab-output']}
        disabled={!enabled}
        aria-current={current ? 'step' : undefined}
        onclick={() => {
          workspace.step = step;
        }}
      >
        {#if step === 'output'}<span class="max-xl:hidden"><Icon name="printer" size={24} /></span>{/if}
        <span class="min-w-0">
          <span class="block truncate text-[20px] leading-6 {current ? 'font-extrabold' : 'font-semibold'}">{title}</span>
          <span class="block truncate text-small leading-[19px]">{note}</span>
        </span>
      </button>
    {/each}
  </nav>
  <div class="flex flex-none items-center gap-4 pb-2.5 max-lg:ml-auto">
    <span class="text-small text-ink-soft max-xl:w-[96px]">{savedNote}</span>
    <LanguageSwitch />
  </div>
</header>
