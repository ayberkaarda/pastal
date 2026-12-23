import type { OrderView } from '#lib/bindings/OrderView.js';
import type { ReportTable } from '#lib/bindings/ReportTable.js';
import type { ReportText } from '#lib/bindings/ReportText.js';
import type { ReportView } from '#lib/bindings/ReportView.js';
import { pieceCounts } from '#lib/model/report.js';
import { m } from '#lib/paraglide/messages.js';
import { day, fixed, metres, percent, short, shortCm } from './format';
import { language } from './language.svelte';
import { ratioText } from './ratio';

/** More columns would not leave enough room for the numbers on paper. */
const MOST_SIZES = 5;
const HARD_SPACE = '\u00a0';

const inMetres = (mm: number, digits: number): string => fixed(mm / 1000, digits);

function squares(mm2: number): string {
  return fixed(mm2 / 1e6, 1);
}

/** Square millimetres, written in square metres. */
export function squareMetres(mm2: number): string {
  return `${squares(mm2)}${HARD_SPACE}m²`;
}

function row(...cells: string[]): ReportTable['rows'][number] {
  return { cells, total: false };
}

function sum(...cells: string[]): ReportTable['rows'][number] {
  return { cells, total: true };
}

function colourTable({ colours, ordered, cut, plies, cloth }: ReportView): ReportTable {
  return {
    title: m.report_colours(),
    head: [m.report_colour(), m.report_ordered(), m.report_cut(), m.report_plies(), m.report_cloth_m()],
    rows: [
      ...colours.map((entry) =>
        row(entry.colour, short(entry.ordered), short(entry.cut), short(entry.plies), inMetres(entry.cloth, 1))
      ),
      sum(m.report_total(), short(ordered), short(cut), short(plies), inMetres(cloth, 1))
    ]
  };
}

function layTable({ lays, plies, cloth }: ReportView): ReportTable {
  return {
    title: m.report_lays(),
    head: [m.report_lay(), m.report_plies(), m.report_length_m(), m.report_efficiency(), m.report_cloth_m()],
    rows: [
      ...lays.map((lay, i) =>
        row(
          m.report_lay_name({ number: i + 1, ratio: ratioText(lay.ratio) }),
          short(lay.plies.reduce((all, ply) => all + ply.plies, 0)),
          inMetres(lay.length, 2),
          percent(lay.efficiency),
          inMetres(lay.cloth, 1)
        )
      ),
      sum(m.report_total(), short(plies), '', '', inMetres(cloth, 1))
    ]
  };
}

function pieceTable(report: ReportView, all: readonly string[]): ReportTable {
  const cut = new Set(report.pieces.map(({ size }) => size ?? ''));
  const sizes = all.filter((size) => cut.has(size));
  const total = [short(report.piece_count), squares(report.pieces_area)];
  const last = [m.report_count(), m.report_area()];
  const title = m.report_pieces();
  if (sizes.length > MOST_SIZES) {
    return {
      title,
      head: [m.report_piece(), ...last],
      rows: [
        ...report.pieces.map(({ name, size, count, area }) =>
          row(size === null ? name : `${name}, ${size}`, short(count), squares(area * count))
        ),
        sum(m.report_total(), ...total)
      ]
    };
  }
  const cutIn = (size: string): number =>
    report.pieces.reduce((all, piece) => all + (piece.size === size ? piece.count : 0), 0);
  return {
    title,
    head: [m.report_piece(), ...sizes, ...last],
    rows: [
      ...pieceCounts(report).map(({ name, bySize, count, area }) =>
        row(name, ...sizes.map((size) => bySize[size] === undefined ? '–' : short(bySize[size])), short(count), squares(area))
      ),
      sum(m.report_total(), ...sizes.map((size) => short(cutIn(size))), ...total)
    ]
  };
}

/** The report in words. The page shows the same texts that a file contains. */
export function reportText(order: OrderView, report: ReportView): ReportText {
  return {
    title: m.report_file_title({ order: order.name, length: metres(report.cloth, 1) }),
    facts: [
      m.report_fact_date({ date: day(Date.now()) }),
      m.report_intro({ width: shortCm(report.width) }),
      m.report_fact_garment({
        length: metres(report.per_garment),
        ordered: short(report.ordered),
        cut: short(report.cut)
      }),
      m.report_fact_waste({
        share: percent(report.waste),
        pieces: squareMetres(report.pieces_area),
        gaps: squareMetres(report.gaps_area),
        ends: squareMetres(report.ends_area)
      })
    ],
    tables: [colourTable(report), layTable(report), pieceTable(report, order.sizes)],
    language: language.current
  };
}
