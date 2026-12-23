<script lang="ts">
  import type { MarkerView } from '#lib/bindings/MarkerView.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { pressKey } from '#lib/editor/keys.js';
  import type { Scene } from '#lib/editor/scene.js';
  import { cm } from '#lib/i18n/format.js';
  import { itemName, violationTitle } from '#lib/i18n/violationText.js';
  import { m } from '#lib/paraglide/messages.js';
  import type { MarkerEditor } from '#lib/state/editor.svelte.js';
  import { jobs } from '#lib/state/jobs.svelte.js';
  import MarkerCanvas from '#lib/ui/MarkerCanvas.svelte';
  import StatusIcon from '#lib/ui/StatusIcon.svelte';
  import PiecePanel from './PiecePanel.svelte';
  import SearchOptions from './SearchOptions.svelte';
  import ViolationPanel from './ViolationPanel.svelte';

  interface Props {
    order: OrderView;
    view: MarkerView;
    scene: Scene;
    editor: MarkerEditor;
    label: string;
    canvas: ReturnType<typeof MarkerCanvas> | undefined;
  }

  let { order, view, scene, editor, label, canvas = $bindable() }: Props = $props();

  let refused = $state(false);

  const locked = $derived(scene.items.filter((item) => item.locked).length);

  /** What a screen reader says after an edit. */
  const spoken = $derived.by((): string => {
    void editor.finished;
    const { item } = editor;
    if (refused) return m.turn_refused();
    if (!item) return '';
    const place = m.piece_at({ piece: itemName(item), x: cm(item.pose.x), y: cm(item.pose.y) });
    const own = editor.violations.filter((violation) => violation.placements.includes(item.index));
    const state =
      own.length === 0 ? m.piece_fine() : own.map((violation) => violationTitle(violation)).join(', ');
    return `${place}. ${item.locked ? `${m.piece_locked()}. ` : ''}${state}.`;
  });

  function show(index: number): void {
    const item = scene.items.find((entry) => entry.index === index);
    if (item) canvas?.show(item);
  }

  function choose(index: number): void {
    refused = false;
    editor.select(index);
    show(index);
  }

  /** Goes through the pieces. Behind the last one, the key leaves the drawing. */
  function tab(event: KeyboardEvent): boolean {
    const step = event.shiftKey ? -1 : 1;
    const { selected } = editor;
    if (selected === null) return false;
    const next = selected + step;
    if (next < 0 || next >= scene.items.length) return false;
    choose(next);
    return true;
  }

  function keydown(event: KeyboardEvent): void {
    refused = false;
    if (event.key === 'Tab') {
      if (tab(event)) event.preventDefault();
      return;
    }
    if (event.key === 'Escape') {
      if (!editor.cancelDrag()) editor.select(null);
      event.preventDefault();
      return;
    }
    if (event.key === 'Home' || event.key === 'End' || (event.key === 'Enter' && editor.selected === null)) {
      if (scene.items.length > 0) choose(event.key === 'End' ? scene.items.length - 1 : 0);
      event.preventDefault();
      return;
    }
    const used = pressKey(event, {
      editor,
      scroll: (dx, dy) => canvas?.scroll(dx, dy),
      refuse: () => {
        refused = true;
      }
    });
    if (used) event.preventDefault();
  }
</script>

<MarkerCanvas
  bind:this={canvas}
  {scene}
  {label}
  overlay={{ selected: editor.item, violated: editor.violated, length: editor.length }}
  editing={{
    choose: (item) => {
      refused = false;
      editor.select(item?.index ?? null);
    },
    dragTo: (x, y) => {
      editor.dragTo(x, y);
    },
    drop: () => {
      editor.drop();
    },
    cancel: () => {
      editor.cancelDrag();
    },
    keydown
  }}
/>
<p class="sr-only" aria-live="polite">{spoken}</p>
<div
  class="mt-3.5 grid grid-cols-[minmax(0,1.74fr)_minmax(0,1fr)_minmax(250px,0.77fr)] max-xl:grid-cols-[minmax(0,1.5fr)_minmax(0,1.1fr)] max-lg:grid-cols-1"
>
  {#if editor.violations.length > 0}
    <ViolationPanel {order} {editor} {scene} {show} />
  {:else}
    <section class="flex flex-col gap-2 bg-table py-4 pr-6 pl-8 max-lg:px-4" aria-labelledby="fine">
      <h2 id="fine" class="flex items-center gap-2.5 text-section font-extrabold">
        <StatusIcon status="good" />{m.no_violations()}
      </h2>
      <p>{m.no_violations_text()}</p>
      <div class="mt-auto">
        <button
          type="button"
          class="button button-main"
          onclick={() => {
            jobs.editing = null;
          }}>{m.edit_done()}</button
        >
      </div>
    </section>
  {/if}
  <PiecePanel {editor} {scene} {show} />
  <section
    class="flex flex-col gap-2 bg-table-deep py-4 pr-8 pl-6 max-xl:col-span-2 max-lg:col-span-1 max-lg:px-4"
    aria-labelledby="again"
  >
    <h2 id="again" class="text-section font-extrabold">{m.search_again_title()}</h2>
    <p class="text-note">
      {locked > 0 ? m.search_again_locked({ count: locked }) : m.search_again_free()}
    </p>
    <div class="mt-auto grid gap-2">
      <SearchOptions {view} label={m.search_again()} />
    </div>
  </section>
</div>
