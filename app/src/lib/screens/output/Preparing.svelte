<script lang="ts">
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { sceneOf } from '#lib/editor/scene.js';
  import type { OfferedMarker } from '#lib/i18n/output.js';
  import { markers } from '#lib/state/markers.svelte.js';
  import { output } from '#lib/state/output.svelte.js';
  import MarkerThumb from '#lib/ui/MarkerThumb.svelte';

  let { order, marker }: { order: OrderView; marker: OfferedMarker } = $props();

  const loaded = $derived(markers.get(marker.marker));

  $effect(() => {
    void markers.epoch;
    void markers.load(marker.marker, order.sizes);
  });
</script>

{#if loaded}
  <MarkerThumb
    scene={sceneOf(loaded.view, loaded.shapes, order.cloth)}
    length={loaded.view.length}
    maxHeight={340}
  />
{/if}
{#if output.preparing}<div class="working max-w-[420px]" aria-hidden="true"></div>{/if}
