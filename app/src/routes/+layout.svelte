<script lang="ts">
  import '../app.css';
  import type { Snippet } from 'svelte';
  import { language } from '#lib/i18n/language.svelte.js';

  let { children }: { children: Snippet } = $props();

  $effect(() => {
    document.documentElement.lang = language.current;
  });
</script>

{@render children()}
