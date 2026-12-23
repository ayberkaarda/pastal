<script lang="ts">
  import { metres } from '#lib/i18n/format.js';
  import type { OfferedMarker } from '#lib/i18n/output.js';
  import { ratioText } from '#lib/i18n/ratio.js';
  import { m } from '#lib/paraglide/messages.js';
  import { output } from '#lib/state/output.svelte.js';
  import StatusIcon from '#lib/ui/StatusIcon.svelte';

  interface Props {
    offered: readonly OfferedMarker[];
    chosen: number | undefined;
  }

  let { offered, chosen }: Props = $props();
</script>

<fieldset>
  <legend class="mb-1 text-section font-extrabold">{m.marker_question()}</legend>
  {#each offered as { marker, number, ratio, length, exported } (marker)}
    <label class="option py-1">
      <input
        type="radio"
        name="marker"
        checked={marker === chosen}
        onchange={() => {
          output.marker = marker;
        }}
      />
      <span class="min-w-0">
        <span class="block">
          {m.marker_entry({ number, ratio: ratioText(ratio), length: metres(length) })}
        </span>
        {#if exported}
          <span class="flex items-center gap-1.5 text-small font-bold">
            <StatusIcon status="good" />{m.exported()}
          </span>
        {/if}
      </span>
    </label>
  {/each}
</fieldset>
