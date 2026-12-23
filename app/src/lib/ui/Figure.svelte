<script lang="ts">
  interface Props {
    label: string;
    value: string;
    unit?: string;
    /** Left out where there is little room. */
    minor?: boolean;
  }

  let { label, value, unit = '', minor = false }: Props = $props();
</script>

<div class={['flex flex-col', minor && 'max-xl:hidden']}>
  <dt class="text-note font-semibold text-ink-soft">{label}</dt>
  <dd class="font-condensed text-figure font-extrabold whitespace-nowrap">
    {value}{#if unit}<span class="ml-1 text-[26px] font-semibold">{unit}</span>{/if}
  </dd>
</div>
