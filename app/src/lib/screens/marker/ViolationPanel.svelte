<script lang="ts">
  import type { ViolationView } from '#lib/bindings/ViolationView.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import type { Scene } from '#lib/editor/scene.js';
  import { pieceName } from '#lib/i18n/errorText.js';
  import { degrees } from '#lib/i18n/format.js';
  import { itemName, tiltOf, violationText } from '#lib/i18n/violationText.js';
  import { nearestDirection } from '#lib/model/geometry.js';
  import { m } from '#lib/paraglide/messages.js';
  import type { MarkerEditor } from '#lib/state/editor.svelte.js';
  import CloseUp from '#lib/ui/CloseUp.svelte';
  import Icon from '#lib/ui/Icon.svelte';

  interface Props {
    order: OrderView;
    editor: MarkerEditor;
    scene: Scene;
    show: (index: number) => void;
  }

  let { order, editor, scene, show }: Props = $props();

  let position = $state(0);

  const violations = $derived(editor.violations);
  /** The violations of the chosen piece come first. */
  const shown: ViolationView | undefined = $derived.by(() => {
    const own = violations.find((violation) => violation.placements.includes(editor.selected ?? -1));
    return own ?? violations[position % violations.length];
  });
  const about = $derived(
    shown?.placements.includes(editor.selected ?? -1) ? editor.selected : (shown?.placements[0] ?? null)
  );
  const item = $derived(
    editor.item?.index === about ? editor.item : (scene.items.find(({ index }) => index === about) ?? null)
  );
  const text = $derived(shown ? violationText(shown, scene, about, order.cloth.min_gap) : null);
  const missing = $derived(shown?.missing === null || !shown ? undefined : order.pieces[shown.missing]);
  const direction = $derived(
    item ? nearestDirection(item.shape.piece.directions, item.pose.degrees) : 0
  );

  function step(by: number): void {
    const now = shown ? violations.indexOf(shown) : 0;
    position = (now + by + violations.length) % violations.length;
    const next = violations[position]?.placements[0];
    editor.select(next ?? null);
    if (next !== undefined) show(next);
  }

  /** The buttons work on the piece of the violation, also if it is not chosen yet. */
  function act(work: () => void): void {
    if (about === null) return;
    editor.select(about);
    work();
  }
</script>

{#if text}
  <section
    class="grid grid-cols-[minmax(0,1fr)_minmax(340px,1.3fr)] gap-[18px] bg-violation py-4 pr-3.5 pl-8 text-white max-lg:px-4 max-sm:grid-cols-1"
    aria-labelledby="violation"
  >
    <div class="min-h-[190px] overflow-hidden rounded-control bg-cloth max-sm:hidden">
      {#if item}<CloseUp {scene} {item} violated={editor.violated} />{/if}
    </div>
    <div class="flex min-w-0 flex-col gap-1">
      <div class="flex items-start justify-between gap-3">
        <h2 id="violation" class="text-section font-extrabold">
          {m.violations_count({ count: violations.length })}: {text.title}
        </h2>
        {#if violations.length > 1}
          <span class="flex flex-none gap-1.5">
            <button type="button" class="button button-tool button-alert-second min-h-[40px]! w-[40px]" aria-label={m.violation_previous()} onclick={() => { step(-1); }}><Icon name="back" size={18} /></button>
            <button type="button" class="button button-tool button-alert-second min-h-[40px]! w-[40px]" aria-label={m.violation_next()} onclick={() => { step(1); }}><Icon name="forward" size={18} /></button>
          </span>
        {/if}
      </div>
      <p class="font-semibold">{item ? itemName(item) : missing ? pieceName(missing) : ''}</p>
      <p class="flex flex-wrap items-baseline gap-x-3">
        {#if text.figure}
          <span class="font-condensed text-[56px] leading-[54px] font-extrabold whitespace-nowrap">{text.figure}</span>
        {/if}
        <span class="text-[20px] font-bold">{text.detail}</span>
      </p>
      <div class="mt-auto flex flex-wrap gap-2 pt-1">
        {#if item && shown?.kind === 'orientation' && tiltOf(item) > 0}
          <button type="button" class="button button-alert" onclick={() => { act(() => { editor.straighten(); }); }}>
            <Icon name="turn" />{m.straighten({ angle: degrees(direction) })}
          </button>
        {/if}
        {#if item}
          <button type="button" class="button button-alert-second" onclick={() => { act(() => { editor.putBack(); }); }}>
            <Icon name="undo" />{m.put_back()}
          </button>
        {/if}
      </div>
    </div>
  </section>
{/if}
