<script lang="ts">
  import { m } from '#lib/paraglide/messages.js';
  import { cm } from '#lib/i18n/format.js';
  import {
    pan,
    readable,
    reveal,
    toCloth,
    whole,
    zoomAt,
    type Camera,
    type Frame
  } from '#lib/editor/camera.js';
  import { Painter, type Overlay, type Saving } from '#lib/editor/painter.js';
  import { hit, violatedIn, type Item, type Scene } from '#lib/editor/scene.js';
  import type { Point } from '#lib/model/geometry.js';

  interface Props {
    scene: Scene;
    overlay?: Overlay | null;
    saving?: Saving | null;
    /** The name of the drawing for screen readers. */
    label: string;
    /** Set if pieces can be chosen and moved. */
    editing?: {
      readonly choose: (item: Item | null) => void;
      readonly dragTo: (x: number, y: number) => void;
      readonly drop: () => void;
      readonly cancel: () => void;
      readonly keydown: (event: KeyboardEvent) => void;
    } | null;
  }

  let { scene, overlay = null, saving = null, label, editing = null }: Props = $props();

  const STEP = 1.25;
  const NOBODY: ReadonlySet<number> = violatedIn([]);
  /** Pixels that the pointer has to move before a piece follows it. */
  const SLACK = 3;

  const hintId = $props.id();
  let below: HTMLCanvasElement;
  let above: HTMLCanvasElement;
  let stage: HTMLElement;
  let painter: Painter | null = null;
  let view: { camera: Camera; frame: Frame } | null = $state.raw(null);
  let grabbing = $state(false);

  /** What the pressed pointer is doing. */
  type Press =
    | { readonly kind: 'pan'; at: Point }
    | { readonly kind: 'piece'; readonly from: Point; readonly offset: Point; moving: boolean };
  let press: Press | null = null;

  const shown = $derived.by(() => {
    if (!view) return null;
    const { camera, frame } = view;
    const visible = frame.width / camera.scale;
    return { left: camera.left, rest: Math.max(0, frame.length - visible), visible };
  });

  $effect(() => {
    const made = new Painter([below, above], (camera, frame) => {
      view = { camera, frame };
    });
    painter = made;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) made.resize(entry.contentRect.width, entry.contentRect.height);
    });
    observer.observe(stage);
    // Registered by hand, because the page must not scroll at the same time.
    stage.addEventListener('wheel', wheel, { passive: false });
    return () => {
      observer.disconnect();
      made.stop();
      painter = null;
    };
  });

  $effect(() => {
    painter?.show(scene, saving);
  });

  $effect(() => {
    painter?.select(overlay ?? {
        selected: null,
        violated: scene.violated,
        partners: NOBODY,
        length: scene.length
      });
  });

  /** Scrolls until a piece can be seen. */
  export function show(item: Item): void {
    if (painter) painter.look(reveal(painter.camera, painter.area, item.box));
  }

  export function focus(): void {
    stage.focus({ preventScroll: true });
  }

  /** Zooms or moves the picture. Returns false for other keys. */
  export function navigate(event: KeyboardEvent): boolean {
    if (!painter || event.ctrlKey || event.altKey || event.metaKey) return false;
    const { width } = painter.area;
    switch (event.key) {
      case '+':
      case '=':
        zoom(STEP);
        return true;
      case '-':
        zoom(1 / STEP);
        return true;
      case 'f':
      case 'F':
        fit();
        return true;
      case 'PageDown':
        painter.look(pan(painter.camera, painter.area, -width * 0.8, 0));
        return true;
      case 'PageUp':
        painter.look(pan(painter.camera, painter.area, width * 0.8, 0));
        return true;
      default:
        return false;
    }
  }

  /** Makes the picture larger or smaller around a point or the middle. */
  export function zoom(factor: number, at?: Point): void {
    if (!painter) return;
    const { camera, area } = painter;
    painter.look(zoomAt(camera, area, factor, at ?? [area.width / 2, area.height / 2]));
  }

  /** Moves the view by pixels to the right and up. */
  export function scroll(dx: number, dy: number): void {
    if (painter) painter.look(pan(painter.camera, painter.area, -dx, dy));
  }

  /** Shows the whole marker, or a readable part if the whole is shown already. */
  export function fit(): void {
    if (!painter) return;
    const { area, camera } = painter;
    const all = whole(area);
    painter.look(Math.abs(camera.scale - all.scale) < 1e-6 ? readable(area) : all);
  }

  function place(event: PointerEvent | WheelEvent): Point {
    const box = stage.getBoundingClientRect();
    return [event.clientX - box.left, event.clientY - box.top];
  }

  function wheel(event: WheelEvent): void {
    if (!painter) return;
    event.preventDefault();
    const { camera, area } = painter;
    const sideways = event.shiftKey ? event.deltaY + event.deltaX : event.deltaX;
    if (event.shiftKey || Math.abs(event.deltaX) > Math.abs(event.deltaY)) {
      painter.look(pan(camera, area, -sideways, 0));
    } else {
      zoom(Math.exp(-event.deltaY * 0.0016), place(event));
    }
  }

  function pointerdown(event: PointerEvent): void {
    if (!painter || event.button !== 0) return;
    const at = place(event);
    const point = toCloth(painter.camera, at);
    const chosen = overlay?.selected ?? null;
    // The chosen piece lies on top, also where another one is drawn later.
    const item = editing ? hit(chosen ? { ...scene, items: [...scene.items, chosen] } : scene, point) : null;
    stage.setPointerCapture(event.pointerId);
    if (item && editing) {
      editing.choose(item);
      press = {
        kind: 'piece',
        from: at,
        offset: [item.pose.x - point[0], item.pose.y - point[1]],
        moving: false
      };
    } else {
      editing?.choose(null);
      press = { kind: 'pan', at };
      grabbing = true;
    }
  }

  function pointermove(event: PointerEvent): void {
    if (!painter || !press) return;
    const at = place(event);
    if (press.kind === 'pan') {
      const [dx, dy] = [at[0] - press.at[0], at[1] - press.at[1]];
      press.at = at;
      painter.look(pan(painter.camera, painter.area, dx, dy));
      return;
    }
    press.moving ||= Math.hypot(at[0] - press.from[0], at[1] - press.from[1]) >= SLACK;
    if (!press.moving) return;
    const [x, y] = toCloth(painter.camera, at);
    editing?.dragTo(x + press.offset[0], y + press.offset[1]);
  }

  function release(): void {
    if (press?.kind === 'piece' && press.moving) editing?.drop();
    press = null;
    grabbing = false;
  }

  /** The system took the pointer away. */
  function interrupt(): void {
    editing?.cancel();
    press = null;
    grabbing = false;
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') press = null;
    if (navigate(event)) event.preventDefault();
    else editing?.keydown(event);
  }
</script>

<div class="flex min-h-0 flex-1 flex-col px-8 max-lg:px-4">
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    bind:this={stage}
    class="relative min-h-[240px] flex-1 touch-none overflow-hidden"
    style:cursor={grabbing ? 'grabbing' : editing ? 'default' : 'grab'}
    role="application"
    tabindex="0"
    aria-label={label}
    aria-describedby={hintId}
    onpointerdown={pointerdown}
    onpointermove={pointermove}
    onpointerup={release}
    onpointercancel={interrupt}
    onkeydown={keydown}
  >
    <canvas bind:this={below} class="absolute inset-0 h-full w-full"></canvas>
    <canvas bind:this={above} class="absolute inset-0 h-full w-full"></canvas>
  </div>
  <p id={hintId} class="sr-only">{editing ? m.canvas_help_edit() : m.canvas_help()}</p>
  {#if shown && shown.rest > 1}
    <input
      class="pan-range"
      type="range"
      min="0"
      max={shown.rest}
      step="any"
      value={shown.left}
      aria-label={m.canvas_scroll()}
      aria-valuetext="{cm(shown.left, 0)} – {cm(shown.left + shown.visible, 0)}"
      oninput={(event) => {
        painter?.look({ ...painter.camera, left: Number(event.currentTarget.value) });
      }}
    />
  {/if}
</div>
