import type { ViolationView } from '#lib/bindings/ViolationView.js';
import type { Item, Scene } from '#lib/editor/scene.js';
import { angleBetween, nearestDirection } from '#lib/model/geometry.js';
import { m } from '#lib/paraglide/messages.js';
import { cm, degrees, millimetres, short } from './format';
import { lookUp } from './lookUp';

/** A violation in words. The figure is the measured value, if there is one. */
export interface ViolationText {
  readonly title: string;
  readonly figure: string | null;
  readonly detail: string;
}

export function itemName(item: Item): string {
  const { name, size } = item.shape.piece;
  const words = [name];
  if (size !== null) words.push(m.size_name({ size }));
  if (item.pose.mirrored) words.push(m.mirrored_side());
  return words.join(', ');
}

/** How far a piece is turned away from its nearest allowed direction. */
export function tiltOf(item: Item): number {
  const { directions } = item.shape.piece;
  return angleBetween(item.pose.degrees, nearestDirection(directions, item.pose.degrees));
}

export function violationTitle(violation: ViolationView): string {
  return lookUp(`violation_${violation.kind}`) ?? violation.kind;
}

/** Describes a violation as seen from the piece `about`. */
export function violationText(
  violation: ViolationView,
  scene: Scene,
  about: number | null,
  minGap: number
): ViolationText {
  const title = violationTitle(violation);
  const text = (detail: string, figure: string | null = null): ViolationText => ({ title, figure, detail });
  const own = scene.items.find((item) => item.index === (about ?? violation.placements[0]));
  const other = scene.items.find(
    (item) => violation.placements.includes(item.index) && item.index !== own?.index
  );
  const neighbour = other ? itemName(other) : '';
  const distance = violation.distance ?? 0;
  switch (violation.kind) {
    case 'orientation': {
      const max = degrees(own?.shape.piece.max_tilt ?? 0);
      return text(m.violation_orientation_detail({ max }), degrees(own ? tiltOf(own) : 0));
    }
    case 'outside': {
      const edge = violation.edge ? (lookUp(`edge_${violation.edge}`) ?? '') : '';
      return text(m.violation_outside_detail({ edge }), cm(distance));
    }
    case 'overlap': {
      const area = `${short((violation.area ?? 0) / 100, 1)}\u00a0cm²`;
      return text(m.violation_overlap_detail({ piece: neighbour }), area);
    }
    case 'gap':
      return text(
        m.violation_gap_detail({ piece: neighbour, min: millimetres(minGap) }),
        millimetres(distance)
      );
    case 'stripe': {
      const across = Math.abs(violation.across ?? 0);
      const along = Math.abs(distance);
      return text(
        m.violation_stripe_detail({ along: millimetres(along), across: millimetres(across) }),
        millimetres(Math.max(along, across))
      );
    }
    case 'flaw':
      return text(m.violation_flaw_detail({ number: String((violation.flaw ?? 0) + 1) }));
    case 'missing':
      return text(m.violation_missing_detail());
    case 'mixed_direction':
      return text(m.violation_mixed_direction_detail());
    case 'wrong_side':
      return text(m.violation_wrong_side_detail());
    case 'unmeasurable':
      return text(m.violation_unmeasurable_detail());
    case 'unexpected':
      return text(m.violation_unexpected_detail());
    case 'repeated':
      return text(m.violation_repeated_detail());
  }
}
