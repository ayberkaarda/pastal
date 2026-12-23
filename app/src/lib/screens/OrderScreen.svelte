<script lang="ts">
  import { onDestroy } from 'svelte';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { jobs } from '#lib/state/jobs.svelte.js';
  import { output } from '#lib/state/output.svelte.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import OrderHeader from '#lib/ui/OrderHeader.svelte';
  import Notices from '#lib/ui/Notices.svelte';
  import ClothScreen from './ClothScreen.svelte';
  import MarkerScreen from './MarkerScreen.svelte';
  import OutputScreen from './OutputScreen.svelte';
  import PatternsScreen from './PatternsScreen.svelte';
  import PlanScreen from './PlanScreen.svelte';

  let { order }: { order: OrderView } = $props();

  onDestroy(() => {
    jobs.reset();
    output.reset();
  });
</script>

<div class="flex min-h-screen flex-col">
  <OrderHeader />
  <Notices />
  {#if workspace.step === 'patterns' || order.open_questions > 0}
    <PatternsScreen {order} />
  {:else if workspace.step === 'cloth'}
    <ClothScreen {order} />
  {:else if workspace.step === 'plan'}
    <PlanScreen {order} />
  {:else if workspace.step === 'output'}
    <OutputScreen {order} />
  {:else}
    <MarkerScreen {order} />
  {/if}
</div>
