import { commands } from '#lib/api/commands.js';
import { toFailure, type CommandFailure } from '#lib/api/errors.js';
import type { MarkerView } from '#lib/bindings/MarkerView.js';
import { prepareShapes, type Shapes } from '#lib/editor/scene.js';

/** A marker with its shapes, ready to be drawn. */
export interface LoadedMarker {
  readonly view: MarkerView;
  readonly shapes: Shapes;
}

/** The markers that were looked at. */
class Markers {
  private loaded: Readonly<Record<number, LoadedMarker>> = $state.raw({});
  private failed: Readonly<Record<number, CommandFailure>> = $state.raw({});
  /** Counts how often everything was forgotten. */
  epoch = $state(0);

  get(marker: number): LoadedMarker | null {
    return this.loaded[marker] ?? null;
  }

  failure(marker: number): CommandFailure | null {
    return this.failed[marker] ?? null;
  }

  async load(marker: number, sizes: readonly string[]): Promise<void> {
    const { epoch } = this;
    if (this.loaded[marker]) return;
    try {
      const [view, shapes] = await Promise.all([
        commands.getMarker(marker),
        commands.getMarkerShapes(marker)
      ]);
      if (epoch !== this.epoch) return;
      this.loaded = { ...this.loaded, [marker]: { view, shapes: prepareShapes(shapes, sizes) } };
    } catch (reason) {
      if (epoch === this.epoch) this.failed = { ...this.failed, [marker]: toFailure(reason) };
    }
  }

  /** Takes over a new state of a marker. */
  put(view: MarkerView): void {
    const known = this.loaded[view.marker];
    if (known) this.loaded = { ...this.loaded, [view.marker]: { ...known, view } };
  }

  /** Forgets everything, because the shapes or the plan changed. */
  clear(): void {
    this.epoch += 1;
    this.loaded = {};
    this.failed = {};
  }
}

export const markers = new Markers();
