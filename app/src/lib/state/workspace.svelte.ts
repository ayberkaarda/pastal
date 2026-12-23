import { commands } from '#lib/api/commands.js';
import { toFailure, type CommandFailure } from '#lib/api/errors.js';
import type { ImportResult } from '#lib/bindings/ImportResult.js';
import type { OrderCard } from '#lib/bindings/OrderCard.js';
import type { OrderView } from '#lib/bindings/OrderView.js';
import type { Saved } from '#lib/bindings/Saved.js';
import type { ShapeView } from '#lib/bindings/ShapeView.js';
import type { Stage } from '#lib/bindings/Stage.js';
import type { UnitName } from '#lib/bindings/UnitName.js';
import type { UnitQuestionView } from '#lib/bindings/UnitQuestionView.js';
import { markers } from './markers.svelte';

export type Screen = 'loading' | 'start' | 'blocked' | 'unit' | 'order';
export type Step = 'patterns' | 'cloth' | 'plan' | 'marker' | 'output';

interface Pending {
  readonly fileName: string;
  readonly question: UnitQuestionView;
}

/** The step on which an order goes on. */
export const STEP_OF: Readonly<Record<Stage, Step>> = {
  patterns: 'patterns',
  cloth: 'cloth',
  plan: 'plan',
  marker: 'marker',
  ready: 'marker'
};

/** What is on the screen, and the order that is open. */
class Workspace {
  screen: Screen = $state('loading');
  step: Step = $state('patterns');
  cards: readonly OrderCard[] = $state.raw([]);
  order: OrderView | null = $state.raw(null);
  drawings: readonly ShapeView[] = $state.raw([]);
  /** A file whose unit has to be chosen before it can be read. */
  pending: Pending | null = $state.raw(null);
  importing = $state(false);
  hovered = $state(false);
  /** The last failure that belongs to no field, and the file it is about. */
  failure: CommandFailure | null = $state.raw(null);
  failedFile: string | null = $state(null);
  saved: Saved | null = $state.raw(null);
  /** The program could not even list the orders. */
  blocked: CommandFailure | null = $state.raw(null);

  private queue: Promise<unknown> = Promise.resolve();

  /** Runs one command after the other, so that no answer overtakes another. */
  inTurn<T>(work: () => Promise<T>): Promise<T> {
    const result = this.queue.then(work);
    this.queue = result.catch(() => undefined);
    return result;
  }

  async showStart(): Promise<void> {
    try {
      this.cards = await commands.listOrders();
      this.screen = 'start';
    } catch (reason) {
      this.blocked = toFailure(reason);
      this.screen = 'blocked';
    }
  }

  /** Saves and closes the order. It stays open if it cannot be saved. */
  async leave(): Promise<void> {
    if (this.screen === 'order' && !(await this.attempt(() => commands.closeOrder()))) return;
    this.order = null;
    this.pending = null;
    this.saved = null;
    markers.clear();
    await this.showStart();
  }

  async open(id: string): Promise<void> {
    await this.attempt(async () => {
      const order = await this.inTurn(() => commands.openOrder(id));
      await this.enter(order, STEP_OF[order.stage]);
    });
  }

  /** Shows an order that was just opened. */
  async enter(order: OrderView, step: Step): Promise<void> {
    markers.clear();
    this.drawings = [];
    await this.accept(order);
    this.pending = null;
    this.failure = null;
    this.saved = null;
    this.step = step;
    this.screen = 'order';
  }

  /** Takes over a new state of the order. */
  async accept(order: OrderView): Promise<void> {
    const before = this.order;
    const redrawn = before?.id !== order.id || before.drawings !== order.drawings;
    if (redrawn || this.drawings.length === 0) {
      markers.clear();
      this.drawings = await commands.getDrawings();
    }
    this.order = order;
  }

  /**
   * Changes the order. A failure is returned, so that it can be shown where it
   * belongs.
   */
  async change(work: () => Promise<OrderView>): Promise<CommandFailure | null> {
    try {
      await this.inTurn(async () => {
        await this.accept(await work());
      });
      return null;
    } catch (reason) {
      return toFailure(reason);
    }
  }

  /** Changes the order and shows a failure above the page. */
  async changeOrTell(work: () => Promise<OrderView>): Promise<boolean> {
    const failure = await this.change(work);
    this.failure = failure;
    this.failedFile = null;
    return failure === null;
  }

  /** Reads the order again, for example after a marker was changed. */
  async refresh(): Promise<void> {
    if (this.screen === 'order') await this.changeOrTell(() => commands.getOrder());
  }

  private async attempt(work: () => Promise<unknown>): Promise<boolean> {
    this.failure = null;
    this.failedFile = null;
    try {
      await work();
      return true;
    } catch (reason) {
      this.failure = toFailure(reason);
      return false;
    }
  }

  // Pattern files

  private async read(fileName: string | null, work: () => Promise<ImportResult>): Promise<void> {
    if (this.importing) return;
    this.importing = true;
    const read = await this.attempt(async () => {
      const result = await this.inTurn(work);
      if (result.kind === 'unit_needed') {
        this.pending = { fileName: result.file_name, question: result.question };
        this.screen = 'unit';
      } else if (result.kind === 'order') {
        await this.enter(result.order, 'patterns');
      }
    });
    if (!read) this.failedFile = fileName;
    this.importing = false;
  }

  async importFile(): Promise<void> {
    await this.read(null, () => commands.importDxf());
  }

  async importDropped(fileName: string): Promise<void> {
    await this.read(fileName, () => commands.importDropped());
  }

  async confirmUnit(unit: UnitName): Promise<void> {
    const fileName = this.pending?.fileName ?? null;
    await this.read(fileName, () => commands.confirmImport(unit));
    // The file is forgotten after a failure, so it has to be chosen again.
    if (this.failure) {
      this.pending = null;
      const { failure, failedFile } = this;
      await this.leave();
      this.failure = failure;
      this.failedFile = failedFile;
    }
  }
}

export const workspace = new Workspace();
