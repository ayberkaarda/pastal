<script lang="ts">
  import { parseCount } from '#lib/i18n/numbers.js';
  import { m } from '#lib/paraglide/messages.js';
  import Icon from './Icon.svelte';

  interface Props {
    label: string;
    value: number;
    max: number;
  }

  let { label, value = $bindable(), max }: Props = $props();
  const id = $props.id();
</script>

<div class="flex flex-col gap-1.5">
  <label class="font-bold" for={id}>{label}</label>
  <span class="flex items-center gap-2">
    <button
      type="button"
      class="button button-icon"
      aria-label="{label}: {m.one_less()}"
      disabled={value <= 0}
      onclick={() => {
        value -= 1;
      }}><Icon name="minus" /></button
    >
    <span class="field w-[84px]">
      <input
        {id}
        class="text-center"
        type="text"
        inputmode="numeric"
        autocomplete="off"
        value={String(value)}
        oninput={(event) => {
          const count = parseCount(event.currentTarget.value);
          if (count !== null && count <= max) value = count;
        }}
        onchange={(event) => {
          const count = parseCount(event.currentTarget.value);
          if (count !== null) value = Math.min(max, count);
          event.currentTarget.value = String(value);
        }}
      />
    </span>
    <button
      type="button"
      class="button button-icon"
      aria-label="{label}: {m.one_more()}"
      disabled={value >= max}
      onclick={() => {
        value += 1;
      }}><Icon name="plus" /></button
    >
  </span>
</div>
