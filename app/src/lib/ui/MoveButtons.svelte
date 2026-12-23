<script lang="ts" module>
  import type { IconName } from './Icon.svelte';

  export interface Move {
    readonly icon: IconName;
    readonly label: string;
    /** Shown beside the arrow. */
    readonly text?: string;
    readonly enabled: boolean;
    readonly go: () => void;
  }
</script>

<script lang="ts">
  import Icon from './Icon.svelte';

  let { label, moves }: { label: string; moves: readonly Move[] } = $props();
</script>

<!-- A button at the border keeps the focus, so it is not disabled. -->
<div class="flex flex-wrap gap-1.5" role="group" aria-label={label}>
  {#each moves as { icon, label: name, text = '', enabled, go } (icon)}
    <button
      type="button"
      class="button button-tool w-auto min-w-[44px] gap-1.5 px-2.5 text-note aria-disabled:border-rule aria-disabled:text-ink-soft"
      aria-label={name}
      aria-disabled={!enabled}
      onclick={() => {
        if (enabled) go();
      }}><Icon name={icon} size={18} />{text}</button
    >
  {/each}
</div>
