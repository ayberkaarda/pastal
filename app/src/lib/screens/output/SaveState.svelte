<script lang="ts">
  import { errorText } from '#lib/i18n/errorText.js';
  import { m } from '#lib/paraglide/messages.js';
  import { output } from '#lib/state/output.svelte.js';
  import StatusIcon from '#lib/ui/StatusIcon.svelte';
</script>

<!-- The region is always there, so that a new text is read out. -->
<div role="status" class="empty:hidden">
  {#if output.saved !== null}
    <p class="flex items-start gap-2.5 rounded-control bg-paper p-3 font-bold">
      <StatusIcon status="good" />
      <span class="min-w-0 break-words">{m.file_saved({ name: output.saved })}</span>
    </p>
  {:else if output.renewed}
    <p class="flex items-start gap-2.5 rounded-control bg-marker-soft p-3">
      <StatusIcon status="open" /><span>{m.file_renewed()}</span>
    </p>
  {/if}
</div>
{#if output.failure}
  <p
    class="flex items-start gap-2.5 rounded-control bg-violation-soft p-3 font-bold text-violation"
    role="alert"
  >
    <StatusIcon status="broken" />{errorText(output.failure)}
  </p>
{/if}
