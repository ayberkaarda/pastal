<script lang="ts">
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { metres } from '#lib/i18n/format.js';
  import type { OfferedMarker } from '#lib/i18n/output.js';
  import { m } from '#lib/paraglide/messages.js';
  import { countKey, output, type FormatName } from '#lib/state/output.svelte.js';
  import PlotterForm from './PlotterForm.svelte';

  let { order, marker }: { order: OrderView; marker: OfferedMarker | undefined } = $props();

  const FORMATS: readonly FormatName[] = ['a3', 'a4', 'roll', 'plotter'];

  const words = $derived({
    a3: { title: m.format_a3(), text: m.format_a3_text() },
    a4: { title: m.format_a4(), text: m.format_a4_text() },
    roll: { title: m.format_roll(), text: m.format_roll_text() },
    plotter: { title: m.format_plotter(), text: m.format_plotter_text() }
  } satisfies Record<FormatName, { title: string; text: string }>);

  /** Only a file that was made tells how many sheets it takes. */
  function amount(format: FormatName): string {
    if (!marker) return '';
    if (format === 'plotter') return metres(marker.length);
    const count = output.counts[countKey(marker.marker, format)];
    return count === undefined ? '' : m.sheet_count({ count });
  }
</script>

<fieldset class="flex flex-col gap-2">
  <legend class="mb-2.5 text-section font-extrabold">{m.format_question()}</legend>
  {#each FORMATS as format (format)}
    <label class="choice grid grid-cols-[28px_1fr] gap-3 px-4 py-2.5">
      <input type="radio" name="format" value={format} bind:group={output.format} />
      <span>
        <span class="flex items-baseline justify-between gap-2">
          <span class="text-lead font-extrabold">{words[format].title}</span>
          <span class="font-condensed text-[25px] leading-7 font-extrabold whitespace-nowrap">
            {amount(format)}
          </span>
        </span>
        <span class="block text-note">{words[format].text}</span>
      </span>
    </label>
  {/each}
</fieldset>
{#if output.format === 'plotter' && marker}<PlotterForm {order} {marker} />{/if}
