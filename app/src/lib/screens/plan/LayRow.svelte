<script lang="ts">
  import type { LayView } from '#lib/bindings/LayView.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { sceneOf } from '#lib/editor/scene.js';
  import { metres, percent, short } from '#lib/i18n/format.js';
  import { dyeOf, isDark } from '#lib/model/dyes.js';
  import { m } from '#lib/paraglide/messages.js';
  import { markers } from '#lib/state/markers.svelte.js';
  import MarkerThumb from '#lib/ui/MarkerThumb.svelte';
  import StatusIcon from '#lib/ui/StatusIcon.svelte';
  import { ratioText } from '#lib/i18n/ratio.js';

  interface Props {
    order: OrderView;
    lay: LayView;
    number: number;
    outdated: boolean;
  }

  let { order, lay, number, outdated }: Props = $props();

  const loaded = $derived(markers.get(lay.marker));
  const failure = $derived(markers.failure(lay.marker));
  const plies = $derived(lay.plies.reduce((sum, { plies }) => sum + plies, 0));

  $effect(() => {
    void markers.epoch;
    void markers.load(lay.marker, order.sizes);
  });
</script>

<section
  class="grid grid-cols-[176px_minmax(0,1fr)_168px] gap-5 max-lg:grid-cols-[176px_minmax(0,1fr)] max-sm:grid-cols-1"
  aria-label={m.lay_number({ number })}
>
  <div class="flex flex-col">
    <h2 class="text-section font-extrabold">{m.lay_number({ number })}</h2>
    <p class="font-condensed text-[28px] leading-[31px] font-extrabold">{ratioText(lay.ratio)}</p>
    <p class="mt-1">{m.lay_length({ length: metres(lay.length) })}</p>
    {#if lay.efficiency > 0}<p>{m.lay_efficiency({ share: percent(lay.efficiency) })}</p>{/if}
    <p class="text-[20px] font-extrabold">{m.lay_cloth({ length: metres(lay.cloth, 1) })}</p>
    {#if lay.too_long && !outdated}
      <p class="mt-1 flex items-center gap-2 text-note font-bold text-violation">
        <StatusIcon status="broken" />{m.lay_too_long()}
      </p>
    {/if}
    {#if lay.violations > 0 && !outdated}
      <p class="mt-1 flex items-center gap-2 text-note font-bold text-violation">
        <StatusIcon status="broken" />{m.lay_violations({ count: lay.violations })}
      </p>
    {/if}
  </div>
  <div class="min-w-0">
    {#if loaded}
      <MarkerThumb
        scene={sceneOf(loaded.view, loaded.shapes, order.cloth)}
        length={order.room.max_length}
        maxHeight={230}
        label={m.lay_picture({ number, length: metres(lay.length) })}
      />
    {:else if failure}
      <p class="pt-8 text-ink-soft">{m.lay_no_picture()}</p>
    {/if}
  </div>
  <div class="mt-[34px] flex min-h-[136px] flex-col self-start border-2 border-ink max-lg:col-start-2 max-sm:col-start-1" role="group" aria-label={m.lay_plies()}>
    {#each lay.plies as ply (ply.colour)}
      {const dye = $derived(dyeOf(ply.colour))}
      <div
        class="flex min-h-[28px] items-center justify-between gap-2 border-b-2 border-ink px-3 text-note leading-5 font-bold"
        style:flex="{ply.plies} 0 0"
        style:background-color={dye ?? '#FCFDFD'}
        style:color={dye && isDark(dye) ? '#FFFFFF' : '#15233B'}
      >
        <span class="truncate">{ply.colour}</span><span>{short(ply.plies)}</span>
      </div>
    {/each}
    <div class="flex justify-between bg-ink px-3 py-1.5 text-[19px] font-extrabold text-white">
      <span>{m.plies()}</span><span>{short(plies)}</span>
    </div>
  </div>
</section>
