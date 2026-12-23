<script lang="ts">
  let { label, value, unit = '' }: { label: string; value: string; unit?: string } = $props();
</script>

<div class="flex flex-col">
  <dt class="text-note font-semibold text-ink-soft">{label}</dt>
  <dd class="font-condensed text-figure font-extrabold whitespace-nowrap">
    {value}{#if unit}<span class="ml-1 text-[26px] font-semibold">{unit}</span>{/if}
  </dd>
</div>
