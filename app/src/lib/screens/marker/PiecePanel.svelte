<script lang="ts">
  import type { Direction } from '#lib/bindings/Direction.js';
  import type { Scene } from '#lib/editor/scene.js';
  import { errorText } from '#lib/i18n/errorText.js';
  import { cm, degrees, list } from '#lib/i18n/format.js';
  import { itemName, tiltOf } from '#lib/i18n/violationText.js';
  import { m } from '#lib/paraglide/messages.js';
  import type { MarkerEditor } from '#lib/state/editor.svelte.js';
  import Icon, { type IconName } from '#lib/ui/Icon.svelte';
  import NumberField from '#lib/ui/NumberField.svelte';

  interface Props {
    editor: MarkerEditor;
    scene: Scene;
    show: (index: number) => void;
  }

  let { editor, scene, show }: Props = $props();

  const item = $derived(editor.item);
  const directions = $derived(item?.shape.piece.directions ?? []);
  const disabled = $derived(item === null || item.locked);

  const ARROWS: readonly {
    icon: IconName;
    dx: number;
    dy: number;
    direction: Direction;
    label: () => string;
  }[] = [
    { icon: 'back', dx: -1, dy: 0, direction: 'left', label: m.move_left },
    { icon: 'forward', dx: 1, dy: 0, direction: 'right', label: m.move_right },
    { icon: 'up', dx: 0, dy: 1, direction: 'up', label: m.move_up },
    { icon: 'down', dx: 0, dy: -1, direction: 'down', label: m.move_down }
  ];

  function move(event: MouseEvent, arrow: (typeof ARROWS)[number]): void {
    if (event.ctrlKey || event.metaKey) editor.slide(arrow.direction);
    else {
      const step = event.shiftKey ? 0.1 : 1;
      editor.nudge(arrow.dx * step, arrow.dy * step);
    }
  }
</script>

<section
  class="flex min-w-0 flex-col gap-2 bg-table px-6 py-4 max-lg:px-4"
  aria-labelledby="piece"
>
  <div class="flex items-center gap-3">
    <h2 id="piece" class="sr-only">{m.piece_panel()}</h2>
    <span class="field min-w-0 flex-1">
      <select
        aria-label={m.piece_choose()}
        value={editor.selected ?? -1}
        onchange={(event) => {
          const index = Number(event.currentTarget.value);
          editor.select(index < 0 ? null : index);
          if (index >= 0) show(index);
        }}
      >
        <option value={-1}>{m.piece_none()}</option>
        {#each scene.items as entry (entry.index)}
          <option value={entry.index}>
            {entry.index + 1}. {itemName(entry)}{editor.violated.has(entry.index)
              ? ` (${m.piece_wrong()})`
              : ''}{entry.locked ? ` (${m.piece_locked()})` : ''}
          </option>
        {/each}
      </select>
    </span>
  </div>
  <p class="text-note leading-[21px]">
    {#if item}
      x {cm(item.pose.x)}, y {cm(item.pose.y)}.
      {m.directions_allowed({ list: list(directions.map((direction) => degrees(direction))) })}
    {:else}
      {m.piece_hint()}
    {/if}
  </p>
  {#if editor.failure}
    <p class="text-note font-bold text-violation" role="alert">{errorText(editor.failure)}</p>
  {/if}
  <div class="flex flex-wrap items-end gap-x-4 gap-y-2">
    <div class="flex gap-2">
      {#each ARROWS as arrow (arrow.direction)}
        <button
          type="button"
          class="button button-icon"
          aria-label={arrow.label()}
          {disabled}
          onclick={(event) => {
            move(event, arrow);
          }}><Icon name={arrow.icon} /></button
        >
      {/each}
    </div>
    {#if item}
      <div class="w-[118px]">
        <NumberField
          label={m.piece_angle()}
          value={item.pose.degrees}
          unit="°"
          digits={2}
          commit={(value) => {
            editor.turnTo(value);
            return Promise.resolve(null);
          }}
        />
      </div>
    {/if}
  </div>
  <p class="text-small">{m.move_help()}</p>
  <div class="mt-auto flex flex-wrap gap-2 pt-1">
    <button
      type="button"
      class="button button-short"
      disabled={disabled || directions.length < 2}
      onclick={() => {
        editor.turn();
      }}><Icon name="turn" size={20} />{directions.length > 2 ? m.turn_next() : '180°'}</button
    >
    <button
      type="button"
      class="button button-short"
      disabled={disabled || (item !== null && tiltOf(item) === 0)}
      onclick={() => {
        editor.straighten();
      }}>{m.straighten_short()}</button
    >
    <button
      type="button"
      class="button button-short"
      disabled={item === null}
      onclick={() => {
        editor.toggleLock();
      }}
      ><Icon name={item?.locked ? 'unlock' : 'lock'} size={20} />{item?.locked
        ? m.unlock()
        : m.lock()}</button
    >
    <button
      type="button"
      class="button button-tool"
      aria-label={m.undo()}
      title={m.undo()}
      disabled={!editor.canUndo}
      onclick={() => {
        editor.undo();
      }}><Icon name="undo" size={20} /></button
    >
    <button
      type="button"
      class="button button-tool"
      aria-label={m.redo()}
      title={m.redo()}
      disabled={!editor.canRedo}
      onclick={() => {
        editor.redo();
      }}><Icon name="redo" size={20} /></button
    >
  </div>
</section>
