<script lang="ts">
  import type { ReportView } from '#lib/bindings/ReportView.js';
  import { metres, short } from '#lib/i18n/format.js';
  import { dyeOf, isDark } from '#lib/model/dyes.js';
  import { axisOf, sharesOf } from '#lib/model/report.js';
  import { m } from '#lib/paraglide/messages.js';

  let { report }: { report: ReportView } = $props();

  /** A bar needs this much room for its own name, in pixels. */
  const ROOM_FOR_NAME = 280;

  let width = $state(0);
  const shares = $derived(sharesOf(report));
  const axis = $derived(
    axisOf(Math.max(...shares.map(({ cloth }) => cloth / 1000)), Math.max(3, Math.floor(width / 120)))
  );
  const end = $derived((axis.at(-1) ?? 1) * 1000);
  const step = $derived((axis[1] ?? 1) * 1000);

  const part = (mm: number): string => `${(mm / end) * 100}%`;
</script>

<section aria-label={m.report_chart()} class="relative min-w-0">
  <div class="mr-6" bind:clientWidth={width}>
    <div class="relative h-[42px]" aria-hidden="true">
      {#each axis as value, i (value)}
        <span
          class={['absolute top-0 text-note font-semibold whitespace-nowrap', i > 0 && '-translate-x-1/2']}
          style:left={part(value * 1000)}>{short(value)}{i === axis.length - 1 ? ' m' : ''}</span
        >
      {/each}
      <svg class="absolute bottom-1 left-0 h-3 w-full overflow-visible" preserveAspectRatio="none">
        {#each axis as value, i (value)}
          <line x1={part(value * 1000)} x2={part(value * 1000)} y1="0" y2="12" stroke="#15233B" stroke-width="2" />
          {#if i < axis.length - 1}
            {#each [1, 2, 3, 4] as tick (tick)}
              {const x = $derived(part(value * 1000 + (tick * step) / 5))}
              <line x1={x} x2={x} y1="6" y2="12" stroke="#15233B" stroke-width="2" />
            {/each}
          {/if}
        {/each}
      </svg>
    </div>
    <ul class="flex flex-col gap-2.5">
      {#each shares as { colour, pieces, gaps, ends, cloth } (colour)}
        {const dye = $derived(dyeOf(colour))}
        {const inside = $derived((pieces / end) * width >= ROOM_FOR_NAME)}
        <li class="flex items-center gap-3">
          <span class="sr-only">
            {m.report_bar({
              colour,
              cloth: metres(cloth, 1),
              pieces: metres(pieces, 1),
              gaps: metres(gaps, 1),
              ends: metres(ends, 1)
            })}
          </span>
          <span
            class="flex h-[64px] flex-none border-3 border-ink bg-ink"
            aria-hidden="true"
            style:width={part(cloth)}
          >
            <span
              class="flex min-w-0 items-center px-3.5 font-condensed text-[31px] font-extrabold"
              style:flex="{pieces} 1 0"
              style:background-color={dye ?? '#FCFDFD'}
              style:color={dye && isDark(dye) ? '#FFFFFF' : '#15233B'}
            >
              {#if inside}{@render name(colour, cloth)}{/if}
            </span>
            <span class="gap-hatch" style:flex="{gaps} 1 0"></span>
            <span class="min-w-[3px]" style:flex="{ends} 1 0"></span>
          </span>
          {#if !inside}
            <span class="flex min-w-0 font-condensed text-[31px] font-extrabold" aria-hidden="true">
              {@render name(colour, cloth)}
            </span>
          {/if}
        </li>
      {/each}
    </ul>
  </div>
</section>

{#snippet name(colour: string, cloth: number)}
  <span class="truncate">{colour}</span><span class="ml-2 flex-none">{metres(cloth, 1)}</span>
{/snippet}
