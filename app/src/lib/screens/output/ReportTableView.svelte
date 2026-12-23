<script lang="ts">
  import type { ReportTable } from '#lib/bindings/ReportTable.js';
  import Dye from '#lib/ui/Dye.svelte';

  interface Props {
    table: ReportTable;
    /** The first column has names of colours. */
    dyed: boolean;
  }

  let { table, dyed }: Props = $props();
  const id = $props.id();
</script>

<h2 {id} class="text-section font-extrabold">{table.title}</h2>
<!-- Focusable, because it scrolls sideways in a narrow window. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="overflow-x-auto" role="region" aria-labelledby={id} tabindex="0">
  <table class="mt-1 w-full border-collapse">
    <thead>
      <tr class="border-b-3 border-ink text-note">
        {#each table.head as head, i (i)}
          <th
            scope="col"
            class={['py-2 font-bold whitespace-nowrap', i === 0 ? 'text-left' : 'pl-4 text-right']}
          >
            {head}
          </th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each table.rows as { cells, total }, r (r)}
        <tr
          class={total
            ? 'border-t-3 border-ink font-extrabold'
            : 'border-t border-rule font-medium first:border-t-0'}
        >
          {#each cells as cell, i (i)}
            {#if i === 0}
              <th scope="row" class={['h-[42px] py-1.5 text-left', total ? 'font-extrabold' : 'font-medium']}>
                <span class="flex items-center gap-2.5">
                  {#if dyed && !total}<Dye name={cell} />{/if}
                  <span class="min-w-0 break-words">{cell}</span>
                </span>
              </th>
            {:else}
              <td class="pl-4 text-right whitespace-nowrap">{cell}</td>
            {/if}
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>
