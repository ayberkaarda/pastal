import { commands } from '#lib/api/commands.js';
import { CommandFailure, toFailure } from '#lib/api/errors.js';
import type { MarkerView } from '#lib/bindings/MarkerView.js';
import type { PlanFinished } from '#lib/bindings/PlanFinished.js';
import type { SearchFinished } from '#lib/bindings/SearchFinished.js';
import type { SearchPreview } from '#lib/bindings/SearchPreview.js';
import { markers } from './markers.svelte';
import { workspace } from './workspace.svelte';

/** A marker that got shorter. */
export interface Improvement {
  /** Seconds since the start of the search. */
  readonly at: number;
  readonly length: number;
  /** Millimetres that were saved by this step. */
  readonly saved: number;
}

export interface Search {
  readonly marker: number;
  readonly seconds: number;
  readonly elapsed: number;
  /** The length before the search, unless that marker broke a rule. */
  readonly startLength: number | null;
  readonly best: SearchPreview | null;
  readonly improvements: readonly Improvement[];
  readonly stopping: boolean;
}

export interface SearchOutcome {
  readonly marker: number;
  readonly failure: CommandFailure | null;
  /** Millimetres that the search saved. */
  readonly saved: number;
  readonly elapsed: number;
}

/** The one job that can run: planning or a search. */
class Jobs {
  /** Markers that were tried, while planning runs. */
  tried: number | null = $state(null);
  planFailure: CommandFailure | null = $state.raw(null);
  search: Search | null = $state.raw(null);
  outcome: SearchOutcome | null = $state.raw(null);
  /** The marker that is worked on by hand. */
  editing: number | null = $state(null);
  private began = 0;
  private editAfter = false;

  get busy(): boolean {
    return this.tried !== null || this.search !== null;
  }

  /** Forgets everything about the last order. */
  reset(): void {
    this.tried = null;
    this.planFailure = null;
    this.search = null;
    this.outcome = null;
    this.editing = null;
  }

  async plan(): Promise<void> {
    this.planFailure = null;
    this.tried = 0;
    try {
      await commands.planCut();
    } catch (reason) {
      this.planFailure = toFailure(reason);
      this.tried = null;
    }
  }

  planProgress(tried: number): void {
    if (this.tried !== null) this.tried = tried;
  }

  async planFinished({ order, error }: PlanFinished): Promise<void> {
    // The order was left in the meantime.
    if (this.tried === null) return;
    if (order) {
      markers.clear();
      this.outcome = null;
      this.editing = null;
      await workspace.accept(order);
    }
    this.planFailure = error ? new CommandFailure(error) : null;
    this.tried = null;
  }

  async startSearch(view: MarkerView, seconds: number): Promise<void> {
    this.outcome = null;
    this.editing = null;
    this.editAfter = false;
    this.began = performance.now();
    this.search = {
      marker: view.marker,
      seconds,
      elapsed: 0,
      startLength: view.violations.length === 0 ? view.length : null,
      best: null,
      improvements: [],
      stopping: false
    };
    try {
      await commands.startNesting(view.marker, seconds);
    } catch (reason) {
      this.finish(toFailure(reason), 0);
    }
  }

  /** Stops the running job. */
  async stop(editAfter = false): Promise<void> {
    this.editAfter = editAfter;
    if (this.search) this.search = { ...this.search, stopping: true };
    try {
      await commands.cancelNesting();
    } catch (reason) {
      workspace.failure = toFailure(reason);
    }
  }

  searchProgress(elapsed: number): void {
    if (this.search) this.search = { ...this.search, elapsed };
  }

  searchImproved(best: SearchPreview): void {
    const { search } = this;
    if (search?.marker !== best.marker) return;
    const last = search.improvements[search.improvements.length - 1]?.length ?? search.startLength;
    // The first markers of a search can be longer than the one that is there.
    if (last !== null && best.length >= last) return;
    const step = {
      at: (performance.now() - this.began) / 1000,
      length: best.length,
      saved: last === null ? 0 : last - best.length
    };
    this.search = { ...search, best, improvements: [...search.improvements, step] };
  }

  async searchFinished({ marker, error }: SearchFinished): Promise<void> {
    if (this.search === null) return;
    if (marker) markers.put(marker);
    const before = this.search.startLength;
    const saved = marker && before !== null ? before - marker.length : 0;
    this.finish(error ? new CommandFailure(error) : null, saved);
    await workspace.refresh();
  }

  private finish(failure: CommandFailure | null, saved: number): void {
    const { search } = this;
    if (!search) return;
    this.outcome = { marker: search.marker, failure, saved, elapsed: search.elapsed };
    if (this.editAfter && !failure) this.editing = search.marker;
    this.search = null;
  }
}

export const jobs = new Jobs();
