<script lang="ts">
  import { language } from '#lib/i18n/language.svelte.js';
  import { m } from '#lib/paraglide/messages.js';

  const LANGUAGES = [
    { locale: 'tr', short: 'TR', name: 'Türkçe' },
    { locale: 'en', short: 'EN', name: 'English' }
  ] as const;
</script>

<div class="flex flex-none rounded-control border-2 border-ink" role="group" aria-label={m.language()}>
  {#each LANGUAGES as { locale, short, name } (locale)}
    <button
      type="button"
      lang={locale}
      class="min-h-[40px] min-w-[44px] px-2 text-body font-bold first:rounded-l-[4px] last:rounded-r-[4px] {language.current ===
      locale
        ? 'bg-ink text-white'
        : 'bg-paper hover:bg-table-deep'}"
      aria-pressed={language.current === locale}
      aria-label="{short}, {name}"
      onclick={() => {
        language.choose(locale);
      }}>{short}</button
    >
  {/each}
</div>
