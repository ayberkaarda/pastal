<script lang="ts">
  import { drawCloth } from '#lib/editor/drawCloth.js';
  import { drawItems } from '#lib/editor/drawPieces.js';
  import type { Pen } from '#lib/editor/pen.js';
  import { RULER, visible } from '#lib/editor/camera.js';
  import { itemsIn, type Item, type Scene } from '#lib/editor/scene.js';

  interface Props {
    scene: Scene;
    /** The piece in the middle, where it is right now. */
    item: Item;
    violated: ReadonlySet<number>;
  }

  let { scene, item, violated }: Props = $props();

  let canvas: HTMLCanvasElement | undefined = $state();
  let width = $state(0);
  let height = $state(0);

  $effect(() => {
    const context = canvas?.getContext('2d');
    if (!canvas || !context || width < 1 || height < 1) return;
    const ratio = window.devicePixelRatio;
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    const { box } = item;
    const scale = Math.min(width / (box.right - box.left), height / (box.high - box.low)) * 0.78;
    const camera = {
      scale,
      left: (box.left + box.right) / 2 - width / 2 / scale,
      high: (box.low + box.high) / 2 + (height / 2 - RULER) / scale
    };
    const frame = { width, height, length: scene.length, across: scene.width };
    const pen: Pen = { context, camera, frame, ratio };
    const patterned = scene.repeatX !== null || scene.repeatY !== null;
    drawCloth(pen, scene);
    const others = itemsIn(scene, visible(camera, frame)).filter(({ index }) => index !== item.index);
    drawItems(pen, [...others, item], ({ index }) => ({
      violated: violated.has(index),
      partner: violated.has(index) && index !== item.index,
      selected: false,
      patterned
    }));
  });
</script>

<div class="relative h-full w-full" bind:clientWidth={width} bind:clientHeight={height}>
  <canvas bind:this={canvas} class="absolute inset-0 h-full w-full" aria-hidden="true"></canvas>
</div>
