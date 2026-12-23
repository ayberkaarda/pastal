<script lang="ts">
  import type { CommandFailure } from '#lib/api/errors.js';
  import type { UnitDoubt } from '#lib/bindings/UnitDoubt.js';
  import type { UnitName } from '#lib/bindings/UnitName.js';
  import { unitName } from '#lib/i18n/decisionText.js';
  import { extent } from '#lib/i18n/format.js';
  import type { Decision } from '#lib/model/decisions.js';
  import { boundsOf, svgPath, type Point } from '#lib/model/geometry.js';
  import { m } from '#lib/paraglide/messages.js';
  import QuestionLayout from './QuestionLayout.svelte';
  import type { UnitChoices } from './units';

  interface Props extends UnitChoices {
    decisions: readonly Decision[];
    doubt?: UnitDoubt | null;
    confirm: (unit: UnitName) => Promise<CommandFailure | null>;
    reopen?: (decision: Decision) => Promise<void>;
    done?: () => void;
    cancel?: () => void;
  }

  let { decisions, choices, chosen, block, outline, doubt = null, confirm, reopen, done, cancel }: Props =
    $props();

  /** A common cloth to compare with, in millimetres. */
  const CLOTH = 1500;
  const [WIDTH, HEIGHT] = [400, 290];

  let answer: UnitName | null = $state(null);
  const selected = $derived(answer ?? chosen);

  const reason = $derived.by(() => {
    switch (doubt) {
      case 'missing':
        return m.unit_missing();
      case 'contradiction':
        return m.unit_contradiction();
      case 'implausible':
        return m.unit_implausible();
      case null:
        return m.unit_chosen();
    }
  });

  /** The piece and the cloth at the same scale, as large as they fit. */
  function drawing(length: number, width: number): { piece: string; band: number; behind: boolean } {
    const scale = Math.min((WIDTH - 24) / length, (HEIGHT - 6) / width, WIDTH / (CLOTH * 2.2));
    const corners: readonly Point[] = outline ?? [
      [0, 0],
      [length, 0],
      [length, width],
      [0, width]
    ];
    const box = boundsOf(corners);
    const size = Math.max(1e-6, box.right - box.left);
    const place = ([x, y]: Point): Point => [
      WIDTH / 2 + ((x - (box.left + box.right) / 2) * length * scale) / size,
      HEIGHT / 2 - ((y - (box.low + box.high) / 2) * length * scale) / size
    ];
    return { piece: svgPath(corners, true, place), band: CLOTH * scale, behind: width < CLOTH };
  }
</script>

<QuestionLayout
  {decisions}
  current="unit"
  {reason}
  title={m.unit_title({ piece: block })}
  intro={outline ? m.unit_intro({ piece: block }) : m.unit_intro_box({ piece: block })}
  action={selected ? m.unit_confirm({ unit: unitName(selected) }) : m.unit_choose()}
  ready={selected !== null}
  confirm={async () => {
    if (selected === null) return null;
    if (selected === chosen) {
      done?.();
      return null;
    }
    const failure = await confirm(selected);
    if (failure === null) done?.();
    return failure;
  }}
  {...reopen ? { reopen } : {}}
  cancel={cancel ?? null}
>
  <fieldset class="grid grid-cols-3 gap-5 max-lg:grid-cols-1">
    <legend class="sr-only">{m.unit_legend()}</legend>
    {#each choices as { unit, length, width } (unit)}
      {const { piece, band, behind } = $derived(drawing(length, width))}
      <label class="choice flex flex-col gap-3.5 p-[18px]">
        <svg aria-hidden="true" viewBox="0 0 {WIDTH} {HEIGHT}" class="block h-auto w-full max-lg:max-h-[200px]">
          {#if behind}
            <rect x="0" y={(HEIGHT - band) / 2} width={WIDTH} height={band} fill="#CBD7DF" />
          {/if}
          <path d={piece} fill="#C3D6F8" stroke="#123F96" stroke-width="3" stroke-linejoin="round" />
          {#if !behind}
            <rect
              x="1"
              y={(HEIGHT - band) / 2}
              width={WIDTH - 2}
              height={band}
              fill="#CBD7DF"
              stroke="#15233B"
              stroke-width="1.6"
            />
          {/if}
        </svg>
        <span class="flex items-center gap-3.5">
          <input
            type="radio"
            name="unit"
            value={unit}
            checked={selected === unit}
            onchange={() => {
              answer = unit;
            }}
          />
          <span class="flex-1 font-condensed text-[46px] leading-[48px] font-extrabold whitespace-nowrap">
            {extent(length)}
          </span>
          <span class="text-[19px] font-bold">{unitName(unit)}</span>
        </span>
      </label>
    {/each}
  </fieldset>
  <p class="font-medium text-ink-soft">{m.unit_note()}</p>
</QuestionLayout>
