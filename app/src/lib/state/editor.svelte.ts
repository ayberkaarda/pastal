import { commands } from '#lib/api/commands.js';
import { toFailure, type CommandFailure } from '#lib/api/errors.js';
import type { Cloth } from '#lib/bindings/Cloth.js';
import type { Direction } from '#lib/bindings/Direction.js';
import type { Edit } from '#lib/bindings/Edit.js';
import type { ViolationView } from '#lib/bindings/ViolationView.js';
import { EditQueue } from '#lib/editor/edits.js';
import { Latest } from '#lib/editor/latest.js';
import { itemAt, partnersOf, sceneOf, violatedIn, type Item, type Scene } from '#lib/editor/scene.js';
import { nearestDirection, nextDirection, type Pose } from '#lib/model/geometry.js';
import { markers, type LoadedMarker } from './markers.svelte';
import { workspace } from './workspace.svelte';

/** A piece on its way to another place. */
interface Drag {
  readonly item: Item;
  /** What would be wrong here, as far as it is known. */
  readonly violations: readonly ViolationView[];
}

/** Working on one marker by hand. */
export class MarkerEditor {
  selected: number | null = $state(null);
  failure: CommandFailure | null = $state.raw(null);
  /** Counts the finished edits, so that each can be announced. */
  finished = $state(0);
  private drag: Drag | null = $state.raw(null);
  private lastViolated: ReadonlySet<number> = violatedIn([]);
  private lastPartners: ReadonlySet<number> = violatedIn([]);
  private readonly marker: number;
  private readonly cloth: () => Cloth;
  private readonly queue = new EditQueue((edit) => this.send(edit));
  private readonly probes = new Latest<Item>((item) => this.probe(item));

  constructor(marker: number, cloth: () => Cloth) {
    this.marker = marker;
    this.cloth = cloth;
  }

  private get loaded(): LoadedMarker | null {
    return markers.get(this.marker);
  }

  readonly scene: Scene | null = $derived.by(() => {
    const { loaded } = this;
    return loaded ? sceneOf(loaded.view, loaded.shapes, this.cloth()) : null;
  });

  readonly canUndo = $derived.by(() => this.loaded?.view.can_undo ?? false);
  readonly canRedo = $derived.by(() => this.loaded?.view.can_redo ?? false);

  /** The chosen piece where it is right now. */
  readonly item: Item | null = $derived.by(() => {
    if (this.drag) return this.drag.item;
    return this.scene?.items.find((item) => item.index === this.selected) ?? null;
  });

  /** Everything that is wrong right now, also while a piece is moved. */
  readonly violations: readonly ViolationView[] = $derived.by(() => {
    const all = this.loaded?.view.violations ?? [];
    const { drag } = this;
    if (!drag) return all;
    const others = all.filter((violation) => !violation.placements.includes(drag.item.index));
    return [...drag.violations, ...others];
  });

  /** Stays the same object as long as its content does. */
  readonly violated: ReadonlySet<number> = $derived.by(() => {
    this.lastViolated = violatedIn(this.violations, this.lastViolated);
    return this.lastViolated;
  });

  readonly partners: ReadonlySet<number> = $derived.by(() => {
    this.lastPartners = partnersOf(this.violations, this.selected, this.lastPartners);
    return this.lastPartners;
  });

  readonly length: number = $derived.by(() => {
    const { scene, drag } = this;
    if (!scene) return 0;
    if (!drag) return scene.length;
    return scene.items.reduce(
      (end, item) => (item.index === drag.item.index ? end : Math.max(end, item.box.right)),
      Math.max(0, drag.item.box.right)
    );
  });

  readonly efficiency: number = $derived.by(() => {
    const view = this.loaded?.view;
    if (!view || this.length <= 0) return 0;
    return (view.efficiency * view.length) / this.length;
  });

  select(index: number | null): void {
    this.selected = index;
    this.failure = null;
  }

  // Moving with the pointer

  dragTo(x: number, y: number): void {
    const item = this.item;
    if (!item || item.locked) return;
    const moved = itemAt(item.index, item.shape, { ...item.pose, x, y }, item.locked);
    this.drag = { item: moved, violations: this.drag?.violations ?? this.own(item.index) };
    this.probes.push(moved);
  }

  drop(): void {
    const { drag } = this;
    if (!drag) return;
    this.probes.clear();
    const { index, pose } = drag.item;
    this.queue.push({ kind: 'move', placement: index, x: pose.x, y: pose.y });
  }

  cancelDrag(): boolean {
    if (!this.drag) return false;
    this.probes.clear();
    this.drag = null;
    return true;
  }

  private own(index: number): ViolationView[] {
    const all = this.loaded?.view.violations ?? [];
    return all.filter((violation) => violation.placements.includes(index));
  }

  private async probe(item: Item): Promise<void> {
    const { x, y, degrees } = item.pose;
    try {
      const probe = { placement: item.index, x, y, degrees };
      const violations = await commands.probePlacement(this.marker, probe);
      if (this.drag?.item.index === item.index) this.drag = { ...this.drag, violations };
    } catch (reason) {
      this.failure = toFailure(reason);
    }
  }

  // Edits

  private change(edit: (placement: number, pose: Pose) => Edit | null): void {
    const item = this.item;
    const next = item && edit(item.index, item.pose);
    if (next) this.queue.push(next);
  }

  nudge(dx: number, dy: number): void {
    this.change((placement) => ({ kind: 'nudge', placement, dx, dy }));
  }

  slide(direction: Direction): void {
    this.change((placement) => ({ kind: 'slide', placement, direction }));
  }

  /** Turns the piece to its next allowed direction. False if there is only one. */
  turn(): boolean {
    const directions = this.item?.shape.piece.directions ?? [];
    if (directions.length < 2) return false;
    this.change((placement, pose) => ({
      kind: 'rotate',
      placement,
      degrees: nextDirection(directions, pose.degrees)
    }));
    return true;
  }

  turnTo(degrees: number): void {
    this.change((placement) => ({ kind: 'rotate', placement, degrees }));
  }

  /** Lays the grain exactly along its nearest allowed direction. */
  straighten(): void {
    const directions = this.item?.shape.piece.directions ?? [];
    this.change((placement, pose) => ({
      kind: 'rotate',
      placement,
      degrees: nearestDirection(directions, pose.degrees)
    }));
  }

  putBack(): void {
    this.change((placement) => ({ kind: 'put_back', placement }));
  }

  toggleLock(): void {
    const item = this.item;
    if (item) this.queue.push({ kind: 'lock', placements: [item.index], locked: !item.locked });
  }

  undo(): void {
    if (this.canUndo) this.queue.push({ kind: 'undo' });
  }

  redo(): void {
    if (this.canRedo) this.queue.push({ kind: 'redo' });
  }

  private async send(edit: Edit): Promise<void> {
    this.failure = null;
    try {
      markers.put(await commands.applyEdit(this.marker, edit));
      this.finished += 1;
    } catch (reason) {
      this.failure = toFailure(reason);
    }
    if (edit.kind === 'move') this.drag = null;
    if (this.queue.nothingWaits) await workspace.refresh();
  }
}
