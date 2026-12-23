<script lang="ts">
  import { errorText } from '#lib/i18n/errorText.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import { focusHeading } from '#lib/ui/focus.js';
  import LanguageSwitch from '#lib/ui/LanguageSwitch.svelte';

  const already = $derived(workspace.blocked?.code === 'already_open');
</script>

<div class="flex min-h-screen flex-col">
  <header class="flex items-center justify-between gap-6 bg-table px-8 py-4">
    <h1 class="font-condensed text-[40px] leading-[42px] font-extrabold">PASTAL</h1>
    <LanguageSwitch />
  </header>
  <main class="flex flex-1 flex-col items-start justify-center gap-4 px-8 pb-24 max-lg:px-4">
    <h2 {@attach focusHeading} class="max-w-[22ch] font-condensed text-question font-extrabold max-lg:text-[44px] max-lg:leading-[48px]">
      {already ? m.already_open_title() : m.blocked_title()}
    </h2>
    <p class="max-w-[60ch] text-lead">
      {already ? m.already_open_text() : workspace.blocked ? errorText(workspace.blocked) : ''}
    </p>
    <button type="button" class="button button-main mt-3" onclick={() => void workspace.showStart()}>
      {m.try_again()}
    </button>
  </main>
</div>
