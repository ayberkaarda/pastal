<script lang="ts">
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import type { OtherPlan } from '#lib/bindings/OtherPlan.js';
  import type { ReportView } from '#lib/bindings/ReportView.js';
  import { fixed, metres, percent, short, shortCm } from '#lib/i18n/format.js';
  import { squareMetres } from '#lib/i18n/report.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import Figure from '#lib/ui/Figure.svelte';

  let { order, report }: { order: OrderView; report: ReportView } = $props();

  const all = $derived(report.pieces_area + report.gaps_area + report.ends_area);

  const uses = $derived([
    {
      look: 'bg-white',
      name: m.report_in_pieces(),
      area: report.pieces_area,
      text: m.report_in_pieces_text({
        area: squareMetres(report.pieces_area),
        count: report.piece_count,
        shown: short(report.piece_count)
      })
    },
    {
      look: 'gap-hatch',
      name: m.report_in_gaps(),
      area: report.gaps_area,
      text: squareMetres(report.gaps_area)
    },
    {
      look: 'bg-ink',
      name: m.report_in_ends(),
      area: report.ends_area,
      text: m.report_in_ends_text({
        area: squareMetres(report.ends_area),
        plies: report.plies,
        loss: shortCm(order.room.end_loss)
      })
    }
  ]);

  function compare({ lays, difference }: OtherPlan): string {
    const length = metres(Math.abs(difference), 1);
    // Less than what the number can show.
    if (Math.abs(difference) < 50) return m.report_other_same({ lays });
    return difference < 0 ? m.report_other_less({ lays, length }) : m.report_other_more({ lays, length });
  }
</script>

<dl class="flex gap-8">
  <Figure label={m.report_per_garment()} value={fixed(report.per_garment / 1000, 2)} unit="m" />
  <Figure label={m.report_waste()} value={percent(report.waste)} />
</dl>
<section aria-labelledby="uses">
  <h2 id="uses" class="mb-2 text-section font-extrabold">{m.report_where()}</h2>
  <ul>
    {#each uses as { look, name, area, text } (name)}
      <li class="flex items-center gap-3 border-t border-rule py-2.5">
        <span class="size-[34px] flex-none border-2 border-ink {look}" aria-hidden="true"></span>
        <span class="min-w-0 flex-1">
          <span class="block text-note font-bold">{name}</span>
          <span class="block text-note">{text}</span>
        </span>
        <span class="font-condensed text-[31px] font-extrabold">
          {percent(all > 0 ? (area / all) * 100 : 0)}
        </span>
      </li>
    {/each}
  </ul>
</section>
<div class="flex flex-col gap-2 text-note">
  <p>
    {m.report_note({ count: report.cut, shown: short(report.cut) })}
    {#if order.cloth.selvedge > 0}
      {m.report_note_selvedge({ width: shortCm(2 * order.cloth.selvedge) })}
    {/if}
  </p>
  {#if report.others.length > 0}
    <ul>
      {#each report.others as other (other.plan)}<li>{compare(other)}</li>{/each}
    </ul>
    <button
      type="button"
      class="link self-start py-1 font-bold"
      onclick={() => {
        workspace.step = 'plan';
      }}>{m.report_compare()}</button
    >
  {/if}
</div>
