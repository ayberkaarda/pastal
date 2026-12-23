<script lang="ts">
  import { dyeOf } from '#lib/model/dyes.js';

  let { name }: { name: string } = $props();
  const dye = $derived(dyeOf(name));
</script>

<!-- A name without a known colour gets a diagonal instead of a guess. -->
<svg aria-hidden="true" class="flex-none" width="22" height="22" viewBox="0 0 22 22">
  <rect x="1" y="1" width="20" height="20" fill={dye ?? '#FCFDFD'} stroke="#15233B" stroke-width="2" />
  {#if dye === null}<path d="M2 20L20 2" stroke="#8296A6" stroke-width="2" />{/if}
</svg>
