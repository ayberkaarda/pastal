<script lang="ts">
  import { m } from '#lib/paraglide/messages.js';
  import type { SizedShape } from './pieces';

  interface Props {
    shapes: readonly SizedShape[];
    /** The pieces that are answered now. */
    chosen: readonly number[];
    choose: (pieces: readonly number[]) => void;
  }

  let { shapes, chosen, choose }: Props = $props();
</script>

{#if shapes.length > 1}
  <fieldset class="flex flex-wrap items-center gap-x-5 gap-y-1">
    <legend class="float-left mr-3 text-note font-bold">{m.scope_legend()}</legend>
    {#each shapes as { index, size, ink } (index)}
      <label class="option">
        <input
          type="checkbox"
          checked={chosen.includes(index)}
          onchange={(event) => {
            const rest = chosen.filter((piece) => piece !== index);
            choose(event.currentTarget.checked ? [...rest, index].sort((a, b) => a - b) : rest);
          }}
        />
        <span class="font-extrabold" style:color={ink.line}>{size ?? m.no_size()}</span>
      </label>
    {/each}
  </fieldset>
{/if}
