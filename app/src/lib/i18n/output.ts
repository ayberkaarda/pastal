import type { OrderView } from '#lib/bindings/OrderView.js';
import type { OutputFormat } from '#lib/bindings/OutputFormat.js';
import type { SheetTexts } from '#lib/bindings/SheetTexts.js';
import type { SizeCount } from '#lib/bindings/SizeCount.js';
import type { PlotterSettings } from '#lib/model/plotter.js';
import { m } from '#lib/paraglide/messages.js';
import type { FormatName, OutputRequest } from '#lib/state/output.svelte.js';
import { language } from './language.svelte';
import { ratioText } from './ratio';

/** A marker as it is offered: its number in the order and on the screen. */
export interface OfferedMarker {
  readonly marker: number;
  readonly number: number;
  readonly ratio: readonly SizeCount[];
  readonly length: number;
  readonly exported: boolean;
}

/** The markers of the chosen plan. */
export function offeredMarkers(order: OrderView): OfferedMarker[] {
  const offered: OfferedMarker[] = [];
  for (const lay of order.plans?.plans[order.plans.chosen]?.lays ?? []) {
    if (offered.some(({ marker }) => marker === lay.marker)) continue;
    const { marker, ratio, length, exported } = lay;
    offered.push({ marker, number: offered.length + 1, ratio, length, exported });
  }
  return offered;
}

function sheetTexts(order: OrderView, { number, ratio }: OfferedMarker): SheetTexts {
  return {
    title: m.print_title({ order: order.name, number, ratio: ratioText(ratio) }),
    square: m.print_square(),
    hint: m.print_hint(),
    above: m.print_above(),
    right: m.print_right(),
    language: language.current
  };
}

export function requestFor(
  order: OrderView,
  chosen: OfferedMarker,
  name: FormatName,
  plotter: PlotterSettings
): OutputRequest {
  const format: OutputFormat =
    name === 'plotter' ? { kind: 'plotter', ...plotter } : { kind: 'pdf', paper: name };
  return { marker: chosen.marker, format, texts: sheetTexts(order, chosen) };
}

/** The name that is suggested for the file. */
export function fileName(order: OrderView, { number }: OfferedMarker, name: FormatName): string {
  const formats: Readonly<Record<FormatName, () => string>> = {
    a3: () => 'A3',
    a4: () => 'A4',
    roll: m.format_name_roll,
    plotter: m.format_name_plotter
  };
  return m.file_marker({ order: order.name, number, format: formats[name]() });
}
