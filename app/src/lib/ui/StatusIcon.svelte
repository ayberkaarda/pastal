<script lang="ts" module>
  export type Status = 'good' | 'broken' | 'open' | 'decided' | 'out';
</script>

<script lang="ts">
  let { status, onRed = false }: { status: Status; onRed?: boolean } = $props();
</script>

{#if status === 'good'}
  <svg aria-hidden="true" class="flex-none" width="24" height="24" viewBox="0 0 24 24">
    <circle cx="12" cy="12" r="12" fill="#15233B" />
    <path d="M6 12.5l4 4 8-8.5" fill="none" stroke="#fff" stroke-width="3" />
  </svg>
{:else if status === 'broken'}
  <svg aria-hidden="true" class="flex-none" width="26" height="24" viewBox="0 0 26 24">
    <path d="M13 0L26 24H0Z" fill={onRed ? '#fff' : '#B5121B'} />
    <path d="M13 8v7M13 18v2.5" stroke={onRed ? '#B5121B' : '#fff'} stroke-width="3" />
  </svg>
{:else if status === 'open'}
  <svg aria-hidden="true" class="flex-none" width="24" height="24" viewBox="0 0 24 24">
    <rect x="1" y="1" width="22" height="22" fill="#FFE27A" stroke="#15233B" stroke-width="2" />
    <path
      d="M8.7 9.2a3.3 3.3 0 1 1 5 2.8c-1.2.8-1.7 1.3-1.7 2.7M12 16.6v2.4"
      fill="none"
      stroke="#15233B"
      stroke-width="2.4"
    />
  </svg>
{:else if status === 'decided'}
  <svg aria-hidden="true" class="flex-none" width="24" height="24" viewBox="0 0 24 24">
    <rect x="1" y="1" width="22" height="22" fill="#FFE27A" stroke="#15233B" stroke-width="2" />
    <path d="M6 12.5l4 4 8-8.5" fill="none" stroke="#15233B" stroke-width="3" />
  </svg>
{:else}
  <svg aria-hidden="true" class="flex-none" width="24" height="24" viewBox="0 0 24 24">
    <rect
      x="1.5"
      y="1.5"
      width="21"
      height="21"
      fill="none"
      stroke="#15233B"
      stroke-width="3"
      stroke-dasharray="4 3"
    />
    <path d="M7 12h10" stroke="#15233B" stroke-width="3" />
  </svg>
{/if}
