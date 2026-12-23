<script lang="ts">
  import { FONTS } from '#lib/editor/pen.js';

  interface Props {
    label: string;
    /** The size of the drawing for the width that is there. */
    sizeFor: (width: number) => { readonly width: number; readonly height: number };
    draw: (context: CanvasRenderingContext2D, ratio: number) => void;
    /** A place was clicked, in pixels. */
    pick: (x: number, y: number) => void;
    /** An arrow key was pressed: steps down and to the right. */
    move: (down: number, right: number) => void;
  }

  let { label, sizeFor, draw, pick, move }: Props = $props();

  let room = $state(0);
  let canvas: HTMLCanvasElement | undefined = $state();
  const size = $derived(sizeFor(room));

  const KEYS: Readonly<Record<string, readonly [number, number]>> = {
    ArrowUp: [-1, 0],
    ArrowDown: [1, 0],
    ArrowLeft: [0, -1],
    ArrowRight: [0, 1]
  };

  $effect(() => {
    const context = canvas?.getContext('2d');
    if (!canvas || !context || room < 1) return;
    const [target, paint, { width, height }] = [canvas, draw, size];
    const ratio = window.devicePixelRatio;
    const redraw = (): void => {
      target.width = Math.round(width * ratio);
      target.height = Math.round(height * ratio);
      paint(context, ratio);
    };
    let current = true;
    redraw();
    void Promise.all(FONTS.map((font) => document.fonts.load(font))).then(() => {
      if (current) redraw();
    });
    return () => {
      current = false;
    };
  });
</script>

<div class="w-full" bind:clientWidth={room}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="cursor-pointer"
    role="application"
    tabindex="0"
    aria-label={label}
    style:width="{size.width}px"
    style:height="{size.height}px"
    onclick={(event) => {
      const box = event.currentTarget.getBoundingClientRect();
      pick(event.clientX - box.left, event.clientY - box.top);
    }}
    onkeydown={(event) => {
      const step = KEYS[event.key];
      if (!step || event.ctrlKey || event.altKey || event.metaKey) return;
      event.preventDefault();
      move(...step);
    }}
  >
    <canvas bind:this={canvas} class="block h-full w-full" aria-hidden="true"></canvas>
  </div>
</div>
