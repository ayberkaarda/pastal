<script lang="ts">
  import { clock, cm, metres } from '#lib/i18n/format.js';
  import { m } from '#lib/paraglide/messages.js';
  import { jobs, type Search } from '#lib/state/jobs.svelte.js';
  import Icon from '#lib/ui/Icon.svelte';
  import LengthCurve from './LengthCurve.svelte';

  let { search }: { search: Search } = $props();

  const latest = $derived(search.improvements.slice(-4).reverse());
</script>

<div class="mt-3.5 grid grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)_minmax(0,1fr)] bg-table max-lg:grid-cols-1">
  <section class="py-3.5 pr-6 pl-8 max-lg:px-4" aria-labelledby="curve">
    <h2 id="curve" class="text-section font-extrabold">{m.curve_title()}</h2>
    <LengthCurve {search} />
  </section>
  <section class="px-6 py-3.5 max-lg:px-4" aria-labelledby="improvements">
    <h2 id="improvements" class="mb-2 text-section font-extrabold">{m.improvements_title()}</h2>
    {#if latest.length === 0}
      <p class="border-t border-rule pt-2 text-note">{m.improvements_none()}</p>
    {:else}
      <ol>
        {#each latest as step, i (step.at)}
          <li
            class="flex min-h-[36px] items-center justify-between gap-2.5 border-t border-rule {i === 0
              ? 'font-extrabold'
              : 'font-medium'}"
          >
            <span>{clock(step.at)}</span>
            <span>{metres(step.length)}</span>
            <span class="w-[86px] text-right">{step.saved > 0 ? `−${cm(step.saved)}` : ''}</span>
          </li>
        {/each}
      </ol>
    {/if}
  </section>
  <section class="flex flex-col gap-2.5 bg-table-deep py-3.5 pr-8 pl-6 max-lg:px-4" aria-labelledby="search">
    <h2 id="search" class="text-section font-extrabold">{m.search_title()}</h2>
    <p class="text-note">{m.search_text()}</p>
    <p class="text-note">{m.search_not_repeatable()}</p>
    <div class="mt-auto grid gap-2">
      <button type="button" class="button button-main" disabled={search.stopping} onclick={() => void jobs.stop()}>
        <Icon name="check" />{search.stopping ? m.stopping() : m.stop_and_take()}
      </button>
      <button type="button" class="button" disabled={search.stopping} onclick={() => void jobs.stop(true)}>
        {m.stop_and_edit()}
      </button>
    </div>
  </section>
</div>
