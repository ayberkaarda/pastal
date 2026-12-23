<script lang="ts">
  import { untrack } from 'svelte';
  import { commands } from '#lib/api/commands.js';
  import type { CommandFailure } from '#lib/api/errors.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import type { Quantities } from '#lib/bindings/Quantities.js';
  import { errorText } from '#lib/i18n/errorText.js';
  import { short } from '#lib/i18n/format.js';
  import { parseCount } from '#lib/i18n/numbers.js';
  import { total } from '#lib/model/plans.js';
  import { newRow, parseCells, quantityAt, rowsOf, type Row } from '#lib/model/table.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import Dye from '#lib/ui/Dye.svelte';
  import Icon from '#lib/ui/Icon.svelte';
  import SizeKey from '#lib/ui/SizeKey.svelte';
  import StatusIcon from '#lib/ui/StatusIcon.svelte';

  interface Props {
    order: OrderView;
    /** What the chosen plan cuts, if it still fits the order. */
    planned: readonly Quantities[] | null;
  }

  let { order, planned }: Props = $props();

  let rows: readonly Row[] = $state.raw(
    untrack(() => (order.order.length > 0 ? rowsOf(order.order) : [newRow(m.colour_new({ number: 1 }))]))
  );
  let failure: CommandFailure | null = $state.raw(null);
  let table: HTMLTableElement;

  const names = $derived(rows.map((row) => row.colour.trim()));
  const badName = $derived(
    rows.find((row, i) => names[i] === '' || names.indexOf(names[i] ?? '') !== i) ?? null
  );
  const badCell = $derived(
    rows.some((row) => Object.values(row.cells).some((text) => text.trim() !== '' && parseCount(text) === null))
  );
  const problem = $derived(
    badName
      ? badName.colour.trim() === ''
        ? m.colour_empty()
        : m.colour_twice({ name: badName.colour })
      : badCell
        ? m.quantity_not_a_count()
        : failure
          ? errorText(failure)
          : null
  );

  function count(row: Row, size: string): number {
    return parseCount(row.cells[size] ?? '') ?? 0;
  }

  function sum(only: { row?: Row; size?: string }): number {
    const some = only.row ? [only.row] : rows;
    const sizes = only.size === undefined ? order.sizes : [only.size];
    return some.reduce((all, row) => all + sizes.reduce((part, size) => part + count(row, size), 0), 0);
  }

  /** Garments that are cut beyond the order; negative if some are missing. */
  function extra(only: { row?: Row; size?: string }): number {
    if (!planned) return 0;
    const fits = (line: Quantities): boolean =>
      (only.row === undefined || line.colour === only.row.colour.trim()) &&
      (only.size === undefined || line.size === only.size);
    return total(planned.filter(fits)) - total(order.order.filter(fits));
  }

  async function save(next: readonly Row[]): Promise<void> {
    rows = next;
    failure = null;
    if (badName || badCell) return;
    const lines = next.flatMap((row) =>
      order.sizes.map((size) => ({ size, colour: row.colour.trim(), quantity: count(row, size) }))
    );
    const wanted = lines.filter((line) => line.quantity > 0);
    const same =
      wanted.length === order.order.length &&
      wanted.every((line) => quantityAt(order.order, line.colour, line.size) === line.quantity);
    if (!same) failure = await workspace.change(() => commands.setQuantities(wanted));
  }

  function edit(id: number, change: Partial<Row>): void {
    void save(rows.map((row) => (row.id === id ? { ...row, ...change } : row)));
  }

  function add(): void {
    let number = rows.length + 1;
    while (names.includes(m.colour_new({ number }))) number += 1;
    const row = newRow(m.colour_new({ number }));
    void save([...rows, row]);
    requestAnimationFrame(() => {
      table.querySelector<HTMLInputElement>(`[data-row="${row.id}"]`)?.select();
    });
  }

  /** Fills the table from the focused cell on with cells of a spreadsheet. */
  function paste(event: ClipboardEvent, at: number, column: number): void {
    const text = event.clipboardData?.getData('text/plain') ?? '';
    if (!/[\t\n]/.test(text.trim())) return;
    event.preventDefault();
    const cells = parseCells(text);
    const next = [...rows];
    cells.forEach((line, i) => {
      const row = next[at + i] ?? newRow(m.colour_new({ number: at + i + 1 }));
      const values = { ...row.cells };
      let { colour } = row;
      line.forEach((value, j) => {
        const size = order.sizes[column + j];
        if (column + j === -1) colour = value;
        else if (size !== undefined) values[size] = value;
      });
      next[at + i] = { ...row, colour, cells: values };
    });
    void save(next);
  }
</script>

{#snippet surplus(value: number)}
  <span class="inline-block w-[32px] text-left text-body font-extrabold text-surplus">
    {#if value !== 0}
      <span aria-hidden="true">{value > 0 ? '+' : '−'}{short(Math.abs(value))}</span>
      <span class="sr-only">
        {value > 0 ? m.surplus({ count: value }) : m.shortage({ count: -value })}
      </span>
    {/if}
  </span>
{/snippet}

<div>
  <!-- With large text the table is wider than the page. The room is for focus outlines. -->
  <div class="relative -m-1.5 overflow-x-auto p-1.5">
  <table bind:this={table} class="w-full border-collapse">
    <thead>
      <tr class="border-b-3 border-ink">
        <th scope="col" class="w-[24%] pb-2 text-left text-note font-bold">{m.ordered_garments()}</th>
        {#each order.sizes as size (size)}
          <th scope="col" class="pb-2 pr-[36px] text-right">
            {#if size === ''}
              <span class="text-note font-bold">{m.column_garments()}</span>
            {:else}
              <SizeKey {size} sizes={order.sizes} compact />
            {/if}
          </th>
        {/each}
        <th scope="col" class="pr-[36px] pb-2 text-right text-note font-bold">{m.total()}</th>
        <th class="w-[44px]"><span class="sr-only">{m.column_change()}</span></th>
      </tr>
    </thead>
    <tbody>
      {#each rows as row, i (row.id)}
        <tr class="h-[50px] border-b border-rule">
          <th scope="row" class="pr-2 text-left">
            <span class="flex items-center gap-2.5">
              <Dye name={row.colour} />
              <input
                class="cell w-full min-w-[120px] text-left text-[19px]! font-bold"
                size="6"
                data-row={row.id}
                type="text"
                maxlength="200"
                value={row.colour}
                aria-label={m.colour_name({ number: i + 1 })}
                aria-invalid={badName === row}
                aria-describedby={badName === row ? 'grid-problem' : undefined}
                onchange={(event) => {
                  edit(row.id, { colour: event.currentTarget.value });
                }}
                onpaste={(event) => {
                  paste(event, i, -1);
                }}
              />
            </span>
          </th>
          {#each order.sizes as size, j (size)}
            {const text = $derived(row.cells[size] ?? '')}
            <td class="text-right">
              <span class="inline-flex items-center gap-1">
                <input
                  class="cell w-[74px] text-right"
                  type="text"
                  inputmode="numeric"
                  autocomplete="off"
                  value={text}
                  placeholder="0"
                  aria-label={size === ''
                    ? m.quantity_of_colour({ colour: row.colour })
                    : m.quantity_of({ colour: row.colour, size })}
                  aria-invalid={text.trim() !== '' && parseCount(text) === null}
                  oninput={(event) => {
                    edit(row.id, { cells: { ...row.cells, [size]: event.currentTarget.value } });
                  }}
                  onpaste={(event) => {
                    paste(event, i, j);
                  }}
                />{@render surplus(extra({ row, size }))}
              </span>
            </td>
          {/each}
          <td class="text-right text-[22px] font-extrabold whitespace-nowrap">
            {short(sum({ row }))}
            {@render surplus(extra({ row }))}
          </td>
          <td>
            <button
              type="button"
              class="button button-tool button-clear border-transparent"
              aria-label={m.colour_remove({ name: row.colour })}
              disabled={rows.length === 1}
              onclick={() => void save(rows.filter((other) => other !== row))}
              ><Icon name="close" size={20} /></button
            >
          </td>
        </tr>
      {/each}
    </tbody>
    <tfoot>
      <tr class="h-[50px] border-t-3 border-ink text-[22px] font-extrabold">
        <th scope="row" class="text-left text-[19px]">{m.total()}</th>
        {#each order.sizes as size (size)}
          <td class="text-right whitespace-nowrap">
            {short(sum({ size }))}
            {@render surplus(extra({ size }))}
          </td>
        {/each}
        <td class="text-right whitespace-nowrap">
          {short(sum({}))}
          {@render surplus(extra({}))}
        </td>
        <td></td>
      </tr>
    </tfoot>
  </table>
  </div>
  <div class="mt-2 flex flex-wrap items-center gap-4">
    <button type="button" class="button button-short" onclick={add}>
      <Icon name="plus" size={20} />{m.colour_add()}
    </button>
    {#if problem}
      <p id="grid-problem" class="flex items-center gap-2 text-note font-bold text-violation" role="alert">
        <StatusIcon status="broken" />{problem}
      </p>
    {/if}
  </div>
</div>
