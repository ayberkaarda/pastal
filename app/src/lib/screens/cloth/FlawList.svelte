<script lang="ts">
  import type { CommandFailure } from '#lib/api/errors.js';
  import type { FlawArea } from '#lib/bindings/FlawArea.js';
  import { short } from '#lib/i18n/format.js';
  import { m } from '#lib/paraglide/messages.js';
  import Icon from '#lib/ui/Icon.svelte';
  import NumberField from '#lib/ui/NumberField.svelte';

  interface Props {
    flaws: readonly FlawArea[];
    /** The flaw whose values are shown. */
    opened: number | null;
    open: (index: number | null) => void;
    add: () => void;
    save: (change: (flaws: readonly FlawArea[]) => FlawArea[]) => Promise<CommandFailure | null>;
  }

  let { flaws, opened, open, add, save }: Props = $props();

  /** Gone if the screen was left in the meantime. */
  let heading: HTMLElement | null = $state(null);

  const FIELDS = $derived([
    { key: 'x', label: m.flaw_x() },
    { key: 'y', label: m.flaw_y() },
    { key: 'length', label: m.flaw_length() },
    { key: 'width', label: m.flaw_width() }
  ] as const);

  function change(index: number, part: Partial<FlawArea>): Promise<CommandFailure | null> {
    return save((now) => now.map((flaw, i) => (i === index ? { ...flaw, ...part } : flaw)));
  }

  async function remove(index: number): Promise<void> {
    open(null);
    await save((now) => now.filter((_, i) => i !== index));
    heading?.focus();
  }
</script>

<div class="flex flex-col gap-1.5">
  <h2 bind:this={heading} tabindex="-1" class="text-[21px] leading-[26px] font-extrabold">
    {flaws.length === 0 ? m.flaws_none() : m.flaws_count({ count: flaws.length })}
  </h2>
  {#if flaws.length > 0}
    <ul>
      {#each flaws as flaw, i (i)}
        <li class="border-t border-ink py-1.5">
          <div class="flex items-center gap-2.5">
            <span
              class="flex size-7 flex-none items-center justify-center rounded-full bg-ink text-small font-extrabold text-white"
              >{i + 1}</span
            >
            <button
              type="button"
              class="link min-h-[36px] flex-1 text-left text-note leading-5"
              aria-expanded={opened === i}
              onclick={() => {
                open(opened === i ? null : i);
              }}
            >
              {m.flaw_text({
                at: short(flaw.x / 10, 0),
                length: short(flaw.length / 10, 1),
                width: short(flaw.width / 10, 1)
              })}<span class="sr-only">, {m.flaw_edit({ number: i + 1 })}</span>
            </button>
            <button
              type="button"
              class="button button-tool button-clear border-transparent"
              aria-label={m.flaw_remove({ number: i + 1 })}
              onclick={() => void remove(i)}><Icon name="close" /></button
            >
          </div>
          {#if opened === i}
            <div class="grid grid-cols-2 gap-2 pt-1 pb-2">
              {#each FIELDS as { key, label } (key)}
                <NumberField
                  {label}
                  value={flaw[key] / 10}
                  unit="cm"
                  commit={(value) => change(i, { [key]: value * 10 })}
                />
              {/each}
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  <button type="button" class="button button-short" onclick={add}>{m.flaw_add()}</button>
</div>
