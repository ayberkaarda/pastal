<script lang="ts">
  import { decodePicture } from '#lib/api/picture.js';
  import { m } from '#lib/paraglide/messages.js';
  import { output, type Prepared } from '#lib/state/output.svelte.js';

  interface Props {
    ready: Prepared;
    page: number;
    /** Millimetres. */
    paper: { readonly width: number; readonly height: number };
    label: string;
  }

  let { ready, page, paper, label }: Props = $props();

  const POINTS = 72 / 25.4;

  let room = $state(0);
  let canvas: HTMLCanvasElement | undefined = $state();
  let failed = $state(false);

  $effect(() => {
    if (!canvas || room < 1) return;
    const [target, of, wanted] = [canvas, ready, page];
    const pixels = room * window.devicePixelRatio;
    const scale = Math.min(4, Math.max(0.01, pixels / (paper.width * POINTS)));
    let current = true;
    const show = async (): Promise<void> => {
      // Several sheets can be passed quickly. Only the last one is drawn.
      await new Promise((resolve) => setTimeout(resolve, 40));
      if (!current) return;
      try {
        const picture = await output.page(of, wanted, scale);
        if (!picture || !current) return;
        const bitmap = await decodePicture(picture);
        if (current) {
          target.width = bitmap.width;
          target.height = bitmap.height;
          target.getContext('2d')?.drawImage(bitmap, 0, 0);
          target.dataset['page'] = String(wanted);
          failed = false;
        }
        bitmap.close();
      } catch {
        failed = current;
      }
    };
    void show();
    return () => {
      current = false;
      // The picture of another sheet must not stand below this name.
      target.width = 0;
      delete target.dataset['page'];
    };
  });
</script>

<div class="min-w-0">
  <div
    class="border-2 border-ink bg-white"
    role="img"
    aria-label={label}
    style:aspect-ratio="{paper.width} / {paper.height}"
    bind:clientWidth={room}
  >
    <canvas bind:this={canvas} class="block h-full w-full" aria-hidden="true"></canvas>
  </div>
  {#if failed}<p class="mt-2 text-note" role="alert">{m.picture_failed()}</p>{/if}
</div>
