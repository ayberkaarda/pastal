import { commands } from '#lib/api/commands.js';
import { toFailure, type CommandFailure } from '#lib/api/errors.js';
import type { OutputFormat } from '#lib/bindings/OutputFormat.js';
import type { OutputView } from '#lib/bindings/OutputView.js';
import type { PageImage } from '#lib/bindings/PageImage.js';
import type { ReportFormat } from '#lib/bindings/ReportFormat.js';
import type { ReportText } from '#lib/bindings/ReportText.js';
import type { SavedFile } from '#lib/bindings/SavedFile.js';
import type { SheetTexts } from '#lib/bindings/SheetTexts.js';
import { readPlotter, type PlotterSettings } from '#lib/model/plotter.js';
import { markers } from './markers.svelte';
import { workspace } from './workspace.svelte';

export type FormatName = 'a3' | 'a4' | 'roll' | 'plotter';

/** Everything that a file is made from. */
export interface OutputRequest {
  readonly marker: number;
  readonly format: OutputFormat;
  readonly texts: SheetTexts;
}

export interface Prepared {
  readonly request: OutputRequest;
  readonly view: OutputView;
}

export function countKey(marker: number, format: FormatName): string {
  return `${marker} ${format}`;
}

/** Why a prepared file cannot be saved any more. */
const OUTDATED: ReadonlySet<string> = new Set([
  'changed_meanwhile',
  'marker_not_valid',
  'plan_outdated'
]);

const STORE = 'pastal.plotter';

function remembered(): string | null {
  try {
    return localStorage.getItem(STORE);
  } catch {
    return null;
  }
}

/**
 * The file that is made, shown and saved. The program keeps only one of them,
 * so files are made one after the other, and answers about an earlier one are
 * thrown away.
 */
class Output {
  view: 'print' | 'report' = $state('print');
  format: FormatName = $state('a3');
  /** The sheets of the files that were made so far, to compare the papers. */
  counts: Readonly<Record<string, number>> = $state.raw({});
  /** The marker that was chosen, by its number in the order. */
  marker: number | null = $state(null);
  /** What was measured on paper. It is about the printer, not about a file. */
  measured = $state('');
  plotter: PlotterSettings = $state.raw(readPlotter(remembered()));
  ready: Prepared | null = $state.raw(null);
  preparing = $state(false);
  saving = $state(false);
  failure: CommandFailure | null = $state.raw(null);
  /** The name of the file that was saved last. */
  saved: string | null = $state(null);
  /** The marker was changed before it was saved, so the file was made again. */
  renewed = $state(false);
  private wanted = '';
  private queue: Promise<CommandFailure | null> = Promise.resolve(null);

  /** Forgets the order. The settings of the plotter belong to the computer. */
  reset(): void {
    this.view = 'print';
    this.marker = null;
    this.forget();
  }

  /** Forgets the file, because the marker can change from now on. */
  forget(): void {
    this.wanted = '';
    this.counts = {};
    this.ready = null;
    this.preparing = false;
    this.failure = null;
    this.saved = null;
    this.renewed = false;
  }

  remember(plotter: PlotterSettings): void {
    this.plotter = plotter;
    try {
      localStorage.setItem(STORE, JSON.stringify(plotter));
    } catch {
      // The settings are then only kept until the program ends.
    }
  }

  /**
   * Makes a file, unless it is there already. Only the last wish is fulfilled.
   * If a value is out of range, `otherwise` is made: the field shows what is
   * wrong, and there is still a file to save.
   */
  async prepare(
    request: OutputRequest,
    otherwise: OutputRequest | null = null
  ): Promise<CommandFailure | null> {
    const wanted = JSON.stringify(request);
    if (wanted === this.wanted) return this.queue;
    const before = this.ready;
    this.wanted = wanted;
    this.ready = null;
    this.preparing = true;
    this.failure = null;
    this.saved = null;
    const work = this.queue.then(async () => {
      if (this.wanted !== wanted) return null;
      const { marker, format, texts } = request;
      try {
        const view = await commands.prepareOutput(marker, format, texts);
        if (this.wanted === wanted) this.show({ request, view });
        return null;
      } catch (reason) {
        const failure = toFailure(reason);
        if (this.wanted !== wanted) return failure;
        this.wanted = '';
        if (failure.code !== 'input_range' || !otherwise) this.failure = failure;
        else if (before) {
          this.ready = before;
          this.wanted = JSON.stringify(before.request);
        } else void this.prepare(otherwise);
        return failure;
      }
    });
    this.queue = work;
    const failure = await work;
    if (this.ready !== null || this.failure !== null) this.preparing = false;
    return failure;
  }

  private show(prepared: Prepared): void {
    const { request, view } = prepared;
    this.ready = prepared;
    if (request.format.kind !== 'pdf' || !view.sheets) return;
    const { rows, columns } = view.sheets;
    const key = countKey(request.marker, request.format.paper);
    this.counts = { ...this.counts, [key]: rows * columns };
  }

  /** A picture of a page, or null if another file is there by now. */
  async page(of: Prepared, page: number, scale: number): Promise<PageImage | null> {
    if (this.ready !== of) return null;
    try {
      const picture = await commands.getOutputPage(page, scale);
      return this.ready === of ? picture : null;
    } catch (reason) {
      if (this.ready !== of) return null;
      throw toFailure(reason);
    }
  }

  async saveMarker(name: string): Promise<void> {
    const { ready, wanted } = this;
    if (!ready || this.saving) return;
    this.renewed = false;
    const failure = await this.save(() => commands.exportMarker(name));
    if (failure === null || !OUTDATED.has(failure.code)) {
      if (this.saved !== null) await workspace.refresh();
      return;
    }
    this.failure = null;
    this.ready = null;
    this.counts = {};
    markers.clear();
    if (this.wanted === wanted) {
      this.wanted = '';
      await this.prepare(ready.request);
      this.renewed = this.ready !== null;
    }
    await workspace.refresh();
  }

  async saveReport(name: string, report: ReportText, format: ReportFormat): Promise<void> {
    if (this.saving) return;
    await this.save(() => commands.exportReport(name, report, format));
  }

  private async save(work: () => Promise<SavedFile | null>): Promise<CommandFailure | null> {
    this.saving = true;
    this.saved = null;
    this.failure = null;
    try {
      const file = await work();
      this.saved = file?.file_name ?? null;
      return null;
    } catch (reason) {
      this.failure = toFailure(reason);
      return this.failure;
    } finally {
      this.saving = false;
    }
  }
}

export const output = new Output();
