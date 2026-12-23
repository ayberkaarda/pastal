<script lang="ts">
  import { inkOf } from '#lib/model/sizes.js';

  let { size, sizes, compact = false }: { size: string; sizes: readonly string[]; compact?: boolean } =
    $props();

  const ink = $derived(inkOf(size, sizes));
</script>

<span
  class="inline-flex items-center gap-2 font-extrabold {compact ? 'text-[22px]' : 'text-[20px]'}"
  style:color={ink.line}
>
  <svg aria-hidden="true" width={compact ? 34 : 52} height={compact ? 6 : 24} viewBox="0 0 {compact ? 34 : 52} {compact ? 6 : 24}">
    {#if !compact}<rect width="52" height="24" fill={ink.fill} />{/if}
    <path
      d={compact ? 'M0 3H34' : 'M0 12H52'}
      stroke={ink.line}
      stroke-width="4"
      stroke-dasharray={ink.dash.join(' ')}
    />
  </svg>
  {size}
</span>
