<script lang="ts">
  import type { Snippet } from 'svelte';
  import { m } from '#lib/paraglide/messages.js';
  import Icon from './Icon.svelte';
  import StatusIcon, { type Status } from './StatusIcon.svelte';

  interface Props {
    status: Status;
    title: string;
    children?: Snippet;
    actions?: Snippet;
    /** Shown as a button if the notice can be put away. */
    dismiss?: (() => void) | null;
  }

  let { status, title, children, actions, dismiss = null }: Props = $props();
</script>

<div
  class="flex items-center gap-4 border-b-2 border-ink px-8 py-3 max-lg:flex-wrap max-lg:px-4 {status ===
  'broken'
    ? 'bg-violation-soft'
    : 'bg-marker-soft'}"
  role={status === 'broken' ? 'alert' : 'status'}
>
  <StatusIcon {status} />
  <div class="min-w-0 flex-1">
    <p class={['font-bold', status === 'broken' && 'text-violation']}>{title}</p>
    {#if children}<div class="text-note">{@render children()}</div>{/if}
  </div>
  {@render actions?.()}
  {#if dismiss}
    <button type="button" class="button button-tool button-clear" aria-label={m.dismiss()} onclick={dismiss}>
      <Icon name="close" size={20} />
    </button>
  {/if}
</div>
