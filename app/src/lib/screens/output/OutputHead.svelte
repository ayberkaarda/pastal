<script lang="ts">
  import { m } from '#lib/paraglide/messages.js';
  import { output } from '#lib/state/output.svelte.js';
  import { focusHeading } from '#lib/ui/focus.js';

  let { title, text }: { title: string; text: string } = $props();

  const views = $derived([
    { view: 'print', name: m.output_print() },
    { view: 'report', name: m.output_report() }
  ] as const);
</script>

<div class="flex items-start justify-between gap-x-6 gap-y-3 max-sm:flex-wrap">
  <div class="min-w-0">
    <h1 {@attach focusHeading} class="text-title font-extrabold">{title}</h1>
    <p class="font-medium text-ink-soft">{text}</p>
  </div>
  <div
    class="flex flex-none rounded-control border-2 border-ink"
    role="group"
    aria-label={m.output_view()}
  >
    {#each views as { view, name } (view)}
      <button
        type="button"
        class={[
          'min-h-[46px] px-4 font-bold first:rounded-l-[4px] last:rounded-r-[4px]',
          output.view === view ? 'bg-ink text-white' : 'bg-paper hover:bg-table'
        ]}
        aria-pressed={output.view === view}
        onclick={() => {
          output.view = view;
        }}>{name}</button
      >
    {/each}
  </div>
</div>
