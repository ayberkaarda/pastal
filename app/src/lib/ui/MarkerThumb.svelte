<script lang="ts">
  import { m } from '#lib/paraglide/messages.js';
  import { cm } from '#lib/i18n/format.js';
  import { drawCloth, drawFrame } from '#lib/editor/drawCloth.js';
  import { drawItems } from '#lib/editor/drawPieces.js';
  import { clear, FONTS, type Pen } from '#lib/editor/pen.js';
  import { RULER, FOOT } from '#lib/editor/camera.js';
  import type { Scene } from '#lib/editor/scene.js';

  interface Props {
    scene: Scene;
    /** The length of the whole drawing in millimetres, for example the table. */
    length: number;
    /** The height of the drawing follows from its width; this is the limit. */
    maxHeight: number;
    ruler?: boolean;
    label?: string;
  }

  let { scene, length, maxHeight, ruler = true, label = '' }: Props = $props();

  let canvas: HTMLCanvasElement | undefined = $state();
  let width = $state(0);

  const top = $derived(ruler ? RULER + FOOT : 0);
  const scale = $derived(
    Math.min(width / Math.max(length, scene.length), (maxHeight - top) / scene.width)
  );
  const height = $derived(scene.width * scale + top);

  $effect(() => {
    const context = canvas?.getContext('2d');
    if (!canvas || !context || width < 1) return;
    const target = canvas;
    const shown = scene;
    const frame = {
      width,
      height,
      length: Math.max(length, shown.length),
      across: shown.width
    };
    const ratio = window.devicePixelRatio;
    const draw = (): void => {
      target.width = Math.round(width * ratio);
      target.height = Math.round(height * ratio);
      // Without a ruler the cloth begins at the upper edge.
      const high = ruler ? shown.width : shown.width - RULER / scale;
      const pen: Pen = { context, frame, ratio, camera: { scale, left: 0, high } };
      clear(pen);
      drawCloth(pen, shown);
      const patterned = shown.repeatX !== null || shown.repeatY !== null;
      drawItems(pen, shown.items, (item) => ({
        violated: shown.violated.has(item.index),
        selected: false,
        patterned
      }));
      if (ruler) drawFrame(pen, shown, shown.length);
    };
    let current = true;
    draw();
    void Promise.all(FONTS.map((font) => document.fonts.load(font))).then(() => {
      if (current) draw();
    });
    return () => {
      current = false;
    };
  });
</script>

<div
  class="w-full"
  role="img"
  aria-label={label || m.marker_drawing({ length: cm(scene.length) })}
  bind:clientWidth={width}
>
  <canvas
    bind:this={canvas}
    class="block"
    aria-hidden="true"
    style:width="{width}px"
    style:height="{height}px"
  ></canvas>
</div>
