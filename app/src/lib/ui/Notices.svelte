<script lang="ts">
  import { commands } from '#lib/api/commands.js';
  import { CommandFailure, toFailure } from '#lib/api/errors.js';
  import { errorText } from '#lib/i18n/errorText.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import Notice from './Notice.svelte';

  let saving = $state(false);

  const unsaved = $derived(workspace.saved?.error ?? null);

  async function save(): Promise<void> {
    saving = true;
    try {
      await commands.saveProject();
      // No event follows if everything is already on the disk.
      if (workspace.saved?.error) workspace.saved = null;
    } catch (reason) {
      workspace.failure = toFailure(reason);
    }
    saving = false;
  }
</script>

{#if workspace.hovered}
  <Notice status="open" title={m.drop_here_order()} />
{/if}
{#if unsaved}
  <Notice status="broken" title={m.save_failed()}>
    {errorText(new CommandFailure(unsaved))}
    {m.save_failed_text()}
    {#snippet actions()}
      <button type="button" class="button button-short" disabled={saving} onclick={() => void save()}>
        {m.save_now()}
      </button>
    {/snippet}
  </Notice>
{/if}
{#if workspace.failure}
  <Notice
    status="broken"
    title={workspace.failedFile ?? m.action_failed()}
    dismiss={() => {
      workspace.failure = null;
    }}
  >
    {errorText(workspace.failure, workspace.order?.pieces ?? [])}
  </Notice>
{/if}
