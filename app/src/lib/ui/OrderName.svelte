<script lang="ts">
  import { tick } from 'svelte';
  import { commands } from '#lib/api/commands.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import Icon from './Icon.svelte';

  let { name }: { name: string } = $props();

  let editing = $state(false);
  let field: HTMLInputElement | undefined = $state();
  let opener: HTMLButtonElement | undefined = $state();

  async function begin(): Promise<void> {
    editing = true;
    await tick();
    field?.select();
  }

  async function end(save: boolean): Promise<void> {
    if (!editing) return;
    const wanted = field?.value.trim() ?? '';
    if (save && wanted !== '' && wanted !== name) {
      await workspace.changeOrTell(() => commands.renameOrder(wanted));
    }
    editing = false;
    await tick();
    opener?.focus();
  }
</script>

{#if editing}
  <input
    bind:this={field}
    class="w-full min-w-0 rounded-control border-2 border-ink bg-paper px-2 text-small font-semibold"
    aria-label={m.order_name()}
    value={name}
    maxlength="200"
    onkeydown={(event) => {
      if (event.key === 'Enter') void end(true);
      if (event.key === 'Escape') void end(false);
    }}
    onblur={() => void end(true)}
  />
{:else}
  <button
    bind:this={opener}
    type="button"
    class="flex min-h-[24px] max-w-full items-center gap-1.5 text-left text-small hover:text-focus"
    aria-label="{name}: {m.order_rename()}"
    onclick={() => void begin()}
  >
    <span class="truncate">{name}</span><Icon name="pencil" size={16} />
  </button>
{/if}
