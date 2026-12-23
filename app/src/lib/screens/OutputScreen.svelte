<script lang="ts">
  import { onDestroy } from 'svelte';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { readinessOf } from '#lib/model/plans.js';
  import { m } from '#lib/paraglide/messages.js';
  import { jobs } from '#lib/state/jobs.svelte.js';
  import { output } from '#lib/state/output.svelte.js';
  import { workspace, type Step } from '#lib/state/workspace.svelte.js';
  import { focusHeading } from '#lib/ui/focus.js';
  import PrintView from './output/PrintView.svelte';
  import ReportPage from './output/ReportPage.svelte';

  let { order }: { order: OrderView } = $props();

  const readiness = $derived(readinessOf(order, jobs.search !== null));

  const missing = $derived.by((): { text: string; step: Step } => {
    switch (readiness.kind) {
      case 'broken':
        return { text: m.output_invalid({ count: readiness.count }), step: 'marker' };
      case 'searching':
        return { text: m.output_searching(), step: 'marker' };
      case 'outdated':
        return { text: m.plan_outdated(), step: 'plan' };
      default:
        return { text: m.output_no_plan(), step: 'plan' };
    }
  });

  // The marker can be changed on the other screens.
  onDestroy(() => {
    output.forget();
  });
</script>

{#if readiness.kind !== 'ready'}
  <main class="flex-1 px-8 py-8 max-lg:px-4">
    <h1 {@attach focusHeading} class="text-title font-extrabold">{m.output_unavailable()}</h1>
    <p class="mt-2 max-w-[60ch]">{missing.text}</p>
    <button
      type="button"
      class="button button-main mt-5"
      onclick={() => {
        workspace.step = missing.step;
      }}>{missing.step === 'marker' ? m.go_to_markers() : m.go_to_plan()}</button
    >
  </main>
{:else}
  <main class="grid flex-1 grid-cols-[minmax(0,1fr)_392px] max-lg:grid-cols-1">
    {#if output.view === 'print'}
      <PrintView {order} />
    {:else}
      <ReportPage {order} />
    {/if}
  </main>
{/if}
