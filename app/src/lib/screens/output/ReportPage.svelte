<script lang="ts">
  import { commands } from '#lib/api/commands.js';
  import { toFailure, type CommandFailure } from '#lib/api/errors.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import type { ReportView } from '#lib/bindings/ReportView.js';
  import { errorText } from '#lib/i18n/errorText.js';
  import { metres, shortCm } from '#lib/i18n/format.js';
  import { reportText } from '#lib/i18n/report.js';
  import { inOrder } from '#lib/model/report.js';
  import { m } from '#lib/paraglide/messages.js';
  import { output } from '#lib/state/output.svelte.js';
  import ClothUse from './ClothUse.svelte';
  import ColourBars from './ColourBars.svelte';
  import OutputHead from './OutputHead.svelte';
  import ReportTableView from './ReportTableView.svelte';
  import SaveState from './SaveState.svelte';

  let { order }: { order: OrderView } = $props();

  let read: ReportView | null = $state.raw(null);
  let failure: CommandFailure | null = $state.raw(null);
  /** With the colours in the order of the table of quantities. */
  const report = $derived(read ? inOrder(read, order.order) : null);
  const text = $derived(report ? reportText(order, report) : null);
  const name = $derived(m.file_report({ order: order.name }));

  async function load(): Promise<void> {
    failure = null;
    try {
      read = await commands.getReport();
    } catch (reason) {
      failure = toFailure(reason);
    }
  }

  // Messages of the other view do not belong here.
  $effect(() => {
    output.forget();
    void load();
  });
</script>

<div class="flex min-w-0 flex-col gap-6 py-5 pr-7 pl-8 max-lg:px-4">
  {#if report && text}
    <OutputHead
      title={m.report_title({ length: metres(report.cloth, 1) })}
      text={m.report_intro({ width: shortCm(report.width) })}
    />
    <ColourBars {report} />
    <div class="grid grid-cols-2 gap-x-8 gap-y-6 max-xl:grid-cols-1">
      {#each text.tables as table, i (i)}
        <div class={['min-w-0', i === 2 && 'xl:col-span-2']}>
          <ReportTableView {table} dyed={i === 0} />
        </div>
      {/each}
    </div>
  {:else if failure}
    <OutputHead title={m.report_failed()} text={errorText(failure)} />
    <button type="button" class="button self-start" onclick={() => void load()}>{m.retry()}</button>
  {:else}
    <OutputHead title={m.report_reading()} text="" />
  {/if}
</div>
<aside
  class="flex flex-col gap-5 bg-table pt-5 pr-8 pl-6 max-lg:px-4"
  aria-label={m.report_where()}
>
  {#if report}<ClothUse {order} {report} />{/if}
  <div class="mt-auto flex flex-col gap-2.5 border-t border-rule bg-table pt-4 pb-5 lg:sticky lg:bottom-0">
    <SaveState />
    <button
      type="button"
      class="button button-main"
      disabled={!text}
      onclick={() => {
        if (text) void output.saveReport(name, text, 'pdf');
      }}>{m.report_save_pdf()}</button
    >
    <button
      type="button"
      class="button"
      disabled={!text}
      onclick={() => {
        if (text) void output.saveReport(name, text, 'csv');
      }}>{m.report_save_csv()}</button
    >
  </div>
</aside>
