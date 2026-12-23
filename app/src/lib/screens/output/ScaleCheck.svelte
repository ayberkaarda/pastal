<script lang="ts">
  import { millimetres, percent } from '#lib/i18n/format.js';
  import { parseNumber } from '#lib/i18n/numbers.js';
  import { judgeScale, SQUARE, TOLERANCE } from '#lib/model/scale.js';
  import { m } from '#lib/paraglide/messages.js';
  import { output } from '#lib/state/output.svelte.js';
  import StatusIcon from '#lib/ui/StatusIcon.svelte';

  const id = $props.id();
  const typed = $derived(output.measured);

  const measured = $derived(parseNumber(typed));
  const result = $derived(measured === null ? null : judgeScale(measured));
  const wrongText = $derived(typed.trim() !== '' && measured === null);
  const wrong = $derived(wrongText || (result !== null && result.kind !== 'right'));

  const verdict = $derived.by((): { title: string; text: string } | null => {
    if (wrongText) return { title: m.field_not_a_number(), text: '' };
    switch (result?.kind) {
      case 'right':
        return { title: m.scale_right(), text: m.scale_right_text({ tolerance: millimetres(TOLERANCE) }) };
      case 'larger':
        return { title: m.scale_larger({ share: percent(result.percent) }), text: m.scale_fix() };
      case 'smaller':
        return { title: m.scale_smaller({ share: percent(result.percent) }), text: m.scale_fix() };
      case 'unlikely':
        return { title: m.scale_unlikely(), text: '' };
      default:
        return null;
    }
  });
</script>

<section
  class="grid grid-cols-[120px_minmax(0,1fr)] gap-6 rounded-card bg-table p-5 max-sm:grid-cols-1 lg:max-xl:grid-cols-1"
  aria-labelledby="{id}-title"
>
  <svg aria-hidden="true" class="max-sm:hidden lg:max-xl:hidden" viewBox="0 0 120 152" width="120" height="152">
    <path d="M2 2H118V118H2ZM60 2V118M2 60H118" fill="#FCFDFD" stroke="#15233B" stroke-width="2" />
    <path d="M2 126V138M118 126V138M2 132H118" stroke="#15233B" stroke-width="2" />
    <text x="60" y="151" text-anchor="middle" font-size="16" font-weight="700" fill="#15233B">
      {SQUARE} mm
    </text>
  </svg>
  <div class="flex min-w-0 flex-col gap-2.5">
    <div>
      <h2 id="{id}-title" class="text-lead font-extrabold">{m.scale_title()}</h2>
      <p class="text-note">{m.scale_text()}</p>
    </div>
    <div class="flex flex-wrap items-end gap-x-5 gap-y-2">
      <div class="flex w-[170px] flex-col gap-1">
        <label class="text-note leading-[21px] font-semibold" for={id}>
          {m.scale_field()}<span class="sr-only">&nbsp;(mm)</span>
        </label>
        <span class={['field', wrong && 'field-wrong']}>
          <input
            {id}
            type="text"
            inputmode="decimal"
            autocomplete="off"
            aria-invalid={wrong}
            aria-describedby="{id}-verdict"
            bind:value={output.measured}
          />
          <span class="text-note font-medium" aria-hidden="true">mm</span>
        </span>
      </div>
      <div id="{id}-verdict" class="min-w-[220px] flex-1" aria-live="polite">
        {#if verdict}
          <p class={['flex items-start gap-2 text-lead font-extrabold', wrong && 'text-violation']}>
            <StatusIcon status={wrong ? 'broken' : 'good'} />{verdict.title}
          </p>
          {#if verdict.text}<p class="text-note">{verdict.text}</p>{/if}
        {/if}
      </div>
    </div>
  </div>
</section>
