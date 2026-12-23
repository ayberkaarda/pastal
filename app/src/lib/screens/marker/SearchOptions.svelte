<script lang="ts" module>
  /** Remembered while the program runs. */
  let seconds = $state(120);
</script>

<script lang="ts">
  import type { MarkerView } from '#lib/bindings/MarkerView.js';
  import { m } from '#lib/paraglide/messages.js';
  import { jobs } from '#lib/state/jobs.svelte.js';
  import Icon from '#lib/ui/Icon.svelte';

  let { view, label, main = false }: { view: MarkerView; label: string; main?: boolean } = $props();

  const DURATIONS = $derived([
    { value: 30, text: m.duration_seconds({ count: 30 }) },
    { value: 120, text: m.duration_minutes({ count: 2 }) },
    { value: 600, text: m.duration_minutes({ count: 10 }) }
  ]);
</script>

<fieldset class="flex flex-wrap gap-x-3.5 max-xl:gap-x-2.5">
  <legend class="sr-only">{m.duration_title()}</legend>
  {#each DURATIONS as { value, text } (value)}
    <label class="option gap-1.5 max-xl:text-note">
      <input type="radio" name="duration" {value} bind:group={seconds} />{text}
    </label>
  {/each}
</fieldset>
<button
  type="button"
  class="button {main ? 'button-main' : ''}"
  disabled={jobs.busy}
  onclick={() => void jobs.startSearch(view, seconds)}
>
  <Icon name="play" />{label}
</button>
