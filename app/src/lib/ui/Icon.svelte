<script lang="ts" module>
  const PATHS = {
    forward: 'M5 12h14M13 6l6 6-6 6',
    back: 'M19 12H5M11 6l-6 6 6 6',
    up: 'M12 19V5M6 11l6-6 6 6',
    down: 'M12 5v14M6 13l6 6 6-6',
    undo: 'M8 5L4 9l4 4M4 9h10a6 6 0 0 1 0 12h-3',
    redo: 'M16 5l4 4-4 4M20 9H10a6 6 0 0 0 0 12h3',
    turn: 'M20 12a8 8 0 1 1-2.4-5.7M20 3v5h-5',
    lock: 'M6 11h12v9H6ZM8.5 11V7.5a3.5 3.5 0 0 1 7 0V11',
    unlock: 'M6 11h12v9H6ZM8.5 11V7.5a3.5 3.5 0 0 1 6.8-1.2',
    check: 'M5 13l5 5 9-11',
    close: 'M6 6l12 12M18 6L6 18',
    plus: 'M12 5v14M5 12h14',
    minus: 'M5 12h14',
    play: 'M8 5l11 7-11 7Z',
    stop: 'M7 7h10v10H7Z',
    pencil: 'M4 20l1-4L16 5l3 3L8 19ZM14 7l3 3',
    whole: 'M4 9V5h4M20 9V5h-4M4 15v4h4M20 15v4h-4',
    printer: 'M7 9V4h10v5M7 17H4V9h16v8h-3M7 14h10v6H7Z',
    file: 'M6 3h8l4 4v14H6ZM14 3v4h4'
  } as const;

  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name, size = 22 }: { name: IconName; size?: number } = $props();
</script>

<svg
  aria-hidden="true"
  class="flex-none"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
>
  <path d={PATHS[name]} />
</svg>
