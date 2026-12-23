import type { LayerUseName } from '#lib/bindings/LayerUseName.js';
import type { PieceView } from '#lib/bindings/PieceView.js';
import type { UnitName } from '#lib/bindings/UnitName.js';
import type { Decision, PieceDecision } from '#lib/model/decisions.js';
import { m } from '#lib/paraglide/messages.js';
import { degrees, millimetres } from './format';

export function unitName(unit: UnitName): string {
  switch (unit) {
    case 'millimetre':
      return m.unit_millimetre();
    case 'centimetre':
      return m.unit_centimetre();
    case 'inch':
      return m.unit_inch();
  }
}

export function layerUse(use: LayerUseName): string {
  switch (use) {
    case 'marks':
      return m.layer_marks();
    case 'cutouts':
      return m.layer_cutouts();
    case 'ignore':
      return m.layer_ignore();
  }
}

/** A name with the sizes that a decision is about. */
function withSizes(decision: PieceDecision): string {
  return [decision.name, ...decision.sizes].join(', ');
}

/** The heading of a decision. */
export function decisionTitle(decision: Decision): string {
  switch (decision.kind) {
    case 'unit':
      return m.decision_unit();
    case 'layer':
      return m.decision_layer({ name: decision.name });
    default:
      return withSizes(decision);
  }
}

/** Copies of a piece in one garment, for example "2 + 2 mirrored". */
export function copies({ as_drawn, mirrored }: Pick<PieceView, 'as_drawn' | 'mirrored'>): string {
  if (mirrored === 0) return String(as_drawn);
  if (mirrored === as_drawn) {
    return as_drawn === 1 ? m.copies_pair() : m.copies_pairs({ count: String(as_drawn) });
  }
  return as_drawn === 0
    ? m.copies_mirrored({ count: String(mirrored) })
    : m.copies_uneven({ drawn: String(as_drawn), mirrored: String(mirrored) });
}

/** What was decided. */
export function decisionText(decision: Decision): string {
  switch (decision.kind) {
    case 'unit':
      return m.decided_unit({ unit: unitName(decision.unit) });
    case 'layer':
      return decision.use === null
        ? m.decision_open()
        : m.decided_layer({ count: String(decision.elements), use: layerUse(decision.use) });
    default: {
      const { answer } = decision;
      switch (answer?.kind) {
        case 'grain':
          return m.decided_grain({ angle: degrees(answer.degrees) });
        case 'gap_is_right':
          return m.decided_gap({ gap: millimetres(decision.gap ?? 0) });
        case 'quantity':
          return m.decided_quantity({ copies: copies(answer) });
        case 'leave_out':
          return m.decided_leave_out();
        case undefined:
          return m.decision_open();
      }
    }
  }
}
