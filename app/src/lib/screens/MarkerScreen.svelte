<script lang="ts">
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import type { MarkerView } from '#lib/bindings/MarkerView.js';
  import { sceneOf, type Scene } from '#lib/editor/scene.js';
  import { cm, metres, percent } from '#lib/i18n/format.js';
  import { errorText } from '#lib/i18n/errorText.js';
  import { ratioText } from '#lib/i18n/ratio.js';
  import { markersOf } from '#lib/model/plans.js';
  import { m } from '#lib/paraglide/messages.js';
  import { MarkerEditor } from '#lib/state/editor.svelte.js';
  import { jobs } from '#lib/state/jobs.svelte.js';
  import { markers, type LoadedMarker } from '#lib/state/markers.svelte.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import { focusHeading } from '#lib/ui/focus.js';
  import MarkerCanvas from '#lib/ui/MarkerCanvas.svelte';
  import EditWorkbench from './marker/EditWorkbench.svelte';
  import MarkerHead from './marker/MarkerHead.svelte';
  import SearchPanel from './marker/SearchPanel.svelte';
  import ValidPanel from './marker/ValidPanel.svelte';

  let { order }: { order: OrderView } = $props();

  let canvas: ReturnType<typeof MarkerCanvas> | undefined = $state();
  let wanted: number | null = $state(jobs.search?.marker ?? jobs.editing);

  const plan = $derived(order.plans?.plans[order.plans.chosen] ?? null);
  const used = $derived(plan ? markersOf(plan) : []);
  const marker = $derived(used.find((number) => number === wanted) ?? used[0] ?? null);
  const all = $derived(
    used.map((number) => ({
      marker: number,
      broken: (plan?.lays ?? []).some((lay) => lay.marker === number && lay.violations > 0)
    }))
  );
  const loaded = $derived(marker === null ? null : markers.get(marker));
  const failure = $derived(marker === null ? null : markers.failure(marker));
  const search = $derived(jobs.search?.marker === marker ? jobs.search : null);
  const editor = $derived(marker === null ? null : new MarkerEditor(marker, () => order.cloth));
  const editing = $derived(
    search === null && loaded !== null && (jobs.editing === marker || loaded.view.violations.length > 0)
  );

  $effect(() => {
    void markers.epoch;
    if (marker !== null) void markers.load(marker, order.sizes);
  });

  // A marker with violations is edited until the user says that it is done.
  $effect(() => {
    if (editing && jobs.editing !== marker) jobs.editing = marker;
  });

  /** The marker, or the best one that a running search has found. */
  function sceneFor({ view, shapes }: LoadedMarker): Scene {
    const best = search?.best;
    if (!best) return sceneOf(view, shapes, order.cloth);
    const { length, placements } = best;
    return sceneOf({ length, placements, violations: [], width: view.width }, shapes, order.cloth);
  }

  function title(view: MarkerView): string {
    const number = used.indexOf(view.marker) + 1;
    if (search) return m.marker_shrinking({ number });
    return m.marker_title({ number, ratio: ratioText(view.ratio) });
  }

  function savingOf(length: number) {
    const start = search?.startLength ?? null;
    if (start === null || start - length < 1) return null;
    return { from: length, to: start, text: m.saved_band({ length: cm(start - length) }) };
  }
</script>

{#if loaded && editor?.scene}
  {const { view } = $derived(loaded)}
  {const scene = $derived(editing ? editor.scene : sceneFor(loaded))}
  {const length = $derived(editing ? editor.length : scene.length)}
  {const efficiency = $derived(editing
    ? editor.efficiency
    : (search?.best?.efficiency ?? view.efficiency))}
  {const label = $derived(m.marker_picture({
    count: view.placements.length,
    length: metres(length),
    share: percent(efficiency)
  }))}
  <main class="flex min-h-[620px] flex-1 flex-col">
    <MarkerHead
      {order}
      {view}
      title={title(view)}
      {length}
      {efficiency}
      remaining={search ? Math.max(0, search.seconds - search.elapsed) : 0}
      {all}
      choose={(number) => {
        wanted = number;
        jobs.editing = null;
      }}
      fixedMarker={jobs.search !== null}
      zoom={(factor) => canvas?.zoom(factor)}
      fit={() => canvas?.fit()}
    />
    <div class="flex min-h-0 flex-1 flex-col">
      {#key marker}
        {#if editing}
          <EditWorkbench {order} {view} {scene} {editor} {label} bind:canvas />
        {:else}
          <MarkerCanvas bind:this={canvas} {scene} {label} saving={savingOf(length)} />
          {#if search}<SearchPanel {search} />{:else}<ValidPanel {order} {view} />{/if}
        {/if}
      {/key}
    </div>
  </main>
{:else if failure || marker === null}
  <main class="flex-1 px-8 py-8">
    <h1 {@attach focusHeading} class="text-title font-extrabold">{m.marker_unavailable()}</h1>
    <p class="mt-2 max-w-[60ch]">
      {order.plans?.outdated ? m.plan_outdated() : failure ? errorText(failure) : m.tab_after_plan()}
    </p>
    <button
      type="button"
      class="button button-main mt-5"
      onclick={() => {
        workspace.step = 'plan';
      }}>{m.go_to_plan()}</button
    >
  </main>
{:else}
  <main class="flex-1 px-8 py-8" aria-busy="true"></main>
{/if}
