<script lang="ts">
  import '../app.css';
  import type { Snippet } from 'svelte';
  import { getLocale } from '#lib/paraglide/runtime.js';

  let { children }: { children: Snippet } = $props();

  $effect(() => {
    document.documentElement.lang = getLocale();
  });
</script>

{@render children()}
