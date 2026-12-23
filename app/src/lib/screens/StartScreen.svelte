<script lang="ts">
  import { errorText } from '#lib/i18n/errorText.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import LanguageSwitch from '#lib/ui/LanguageSwitch.svelte';
  import SizesPicture from '#lib/ui/SizesPicture.svelte';
  import StatusIcon from '#lib/ui/StatusIcon.svelte';
  import OrderTable from './start/OrderTable.svelte';
  import Recovery from './start/Recovery.svelte';

  const interrupted = $derived(
    workspace.cards.find((card) => card.interrupted && card.problem === null) ?? null
  );
</script>

<div class="flex min-h-screen flex-col">
  <header class="flex flex-wrap items-center justify-between gap-x-6 gap-y-2 bg-table px-8 py-4 max-lg:px-4">
    <h1 class="font-condensed text-[40px] leading-[42px] font-extrabold">PASTAL</h1>
    <div class="flex items-center gap-6">
      <p class="font-semibold">{m.local_files_note()}</p>
      <LanguageSwitch />
    </div>
  </header>
  <main class="flex flex-1 flex-col">
    {#if interrupted}
      {#key interrupted.id}<Recovery card={interrupted} />{/key}
    {/if}
    <div class="grid flex-1 grid-cols-[minmax(0,1fr)_440px] max-lg:grid-cols-1">
      <section class="px-8 pt-6 pb-8 max-lg:px-4" aria-labelledby="orders">
        <h2 id="orders" class="text-section font-extrabold">{m.orders_heading()}</h2>
        <OrderTable cards={workspace.cards} />
      </section>
      <section class="flex flex-col gap-3.5 bg-table px-8 pt-6 pb-7 max-lg:px-4" aria-labelledby="new-order">
        <h2 id="new-order" class="text-section font-extrabold">{m.new_order()}</h2>
        <div
          class="flex flex-1 flex-col justify-between gap-3 rounded-card border-3 border-dashed border-ink px-5 pt-4 pb-5 {workspace.hovered
            ? 'bg-marker'
            : 'bg-paper'}"
        >
          <SizesPicture />
          <div class="flex flex-col gap-4 text-center">
            <p>{workspace.hovered ? m.drop_now() : m.drop_here()}</p>
            {#if workspace.failure}
              <div class="flex items-start gap-3 rounded-control bg-violation-soft p-3 text-left" role="alert">
                <StatusIcon status="broken" />
                <div class="min-w-0">
                  <p class="font-bold break-words text-violation">
                    {workspace.failedFile ?? m.start_failed()}
                  </p>
                  <p class="text-note">{errorText(workspace.failure)}</p>
                </div>
              </div>
            {/if}
          </div>
          <button
            type="button"
            class="button button-main"
            disabled={workspace.importing}
            onclick={() => void workspace.importFile()}
          >
            {workspace.importing ? m.reading_file() : m.open_dxf()}
          </button>
        </div>
      </section>
    </div>
  </main>
</div>
