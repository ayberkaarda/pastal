<script lang="ts">
  import { rangeText } from '#lib/i18n/errorText.js';
  import type { CommandFailure } from '#lib/api/errors.js';
  import { editable } from '#lib/i18n/format.js';
  import { parseCount, parseNumber } from '#lib/i18n/numbers.js';
  import { m } from '#lib/paraglide/messages.js';
  import StatusIcon from './StatusIcon.svelte';

  interface Props {
    label: string;
    value: number;
    unit?: string;
    /** Digits after the comma. Zero only accepts whole numbers. */
    digits?: number;
    /** A text below the field. */
    hint?: string;
    /** The label stands inside the field, before the number. */
    inline?: boolean;
    /** Takes the new value over and returns why it was refused. */
    commit: (value: number) => Promise<CommandFailure | null>;
  }

  let { label, value, unit = '', digits = 1, hint = '', inline = false, commit }: Props = $props();

  const id = $props.id();
  /** What was typed and not taken over yet. */
  let draft: string | null = $state(null);
  let refusal: CommandFailure | 'number' | null = $state.raw(null);
  const problem = $derived.by((): string | null => {
    if (refusal === null) return null;
    if (refusal === 'number') return digits === 0 ? m.field_not_a_count() : m.field_not_a_number();
    return refusal.code === 'input_range' ? rangeText(refusal.details) : m.field_refused();
  });

  /** Enter also reports a change, so the same text would be taken over twice. */
  let sent: string | null = null;

  async function take(): Promise<void> {
    if (draft === null || draft === sent) return;
    const text = draft;
    const number = digits === 0 ? parseCount(text) : parseNumber(text);
    sent = text;
    refusal = number === null ? 'number' : await commit(number);
    sent = null;
    if (refusal === null && draft === text) draft = null;
  }
</script>

<div class="flex w-full flex-col gap-1">
  {#snippet title()}
    <label class="text-note leading-[21px] font-semibold" for={id}>
      {label}{#if unit}<span class="sr-only">&nbsp;({unit})</span>{/if}
    </label>
  {/snippet}
  {#if !inline}{@render title()}{/if}
  <span class={['field', problem !== null && 'field-wrong']}>
    {#if inline}{@render title()}{/if}
    <input
      {id}
      class={[inline && 'text-right']}
      type="text"
      inputmode={digits === 0 ? 'numeric' : 'decimal'}
      autocomplete="off"
      value={draft ?? editable(value, digits)}
      aria-invalid={problem !== null}
      aria-describedby={problem !== null || hint ? `${id}-note` : undefined}
      oninput={(event) => {
        draft = event.currentTarget.value;
      }}
      onchange={() => void take()}
      onkeydown={(event) => {
        if (event.key === 'Enter') void take();
        if (event.key === 'Escape' && draft !== null) {
          event.stopPropagation();
          draft = null;
          refusal = null;
        }
      }}
    />
    {#if unit}<span class={['text-note font-medium', inline && 'ml-1.5']} aria-hidden="true">{unit}</span>{/if}
  </span>
  {#if problem !== null}
    <p id="{id}-note" class="flex items-start gap-2 text-small font-bold text-violation" role="alert">
      <StatusIcon status="broken" />{problem}
    </p>
  {:else if hint}
    <p id="{id}-note" class="text-small">{hint}</p>
  {/if}
</div>
