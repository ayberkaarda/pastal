//! The judge of a marker. It shares no code with the solver.
//!
//! The solver works on simplified shapes with fast approximate tests. This
//! module looks at the original outlines, measures with integer coordinates
//! where that is possible and intersects polygons with `geo` otherwise. A
//! [`ValidMarker`] can only be created here, so code that accepts nothing else
//! cannot export a marker that was not checked.

use std::collections::{BTreeMap, BTreeSet};

use geo::{
    Area, BooleanOps, Buffer, Distance, Euclidean, LineString, MultiPolygon, Polygon, coord,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Bounds, Outline, Point, Pose, Rotation, Um};

/// Identifies a piece of one size within a marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PieceId(pub u32);

/// One copy of a piece that the marker has to contain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequiredCopy {
    /// Number of the copy, unique within the piece.
    pub copy: u32,
    /// The garment that this copy belongs to.
    pub garment: u32,
    /// Whether this copy has to be mirrored. `None` allows both, which is right
    /// when the fabric is spread face to face.
    pub mirrored: Option<bool>,
}

/// Directions in which a piece may lie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrientationRule {
    /// Allowed quarter turns: 0°, 90°, 180° and 270°.
    pub quarter_turns: [bool; 4],
    /// Allowed deviation from a quarter turn, in thousandths of a degree.
    pub max_tilt: i32,
}

impl OrientationRule {
    /// With the grain, in both directions.
    pub const TWO_WAY: Self = Self {
        quarter_turns: [true, false, true, false],
        max_tilt: 0,
    };
    /// With the grain, in one direction only, for fabric with a nap.
    pub const ONE_WAY: Self = Self {
        quarter_turns: [true, false, false, false],
        max_tilt: 0,
    };

    fn allows(&self, rotation: Rotation) -> bool {
        let turns = [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270];
        turns
            .iter()
            .zip(self.quarter_turns)
            .any(|(turn, allowed)| allowed && rotation.distance(*turn) <= self.max_tilt)
    }
}

/// Where the pattern of the fabric has to meet the piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripeRule {
    /// The matching point in the coordinates of the piece.
    pub reference: Point,
    /// What the matching point has to meet.
    pub target: StripeTarget,
}

/// The wanted position of a matching point within the pattern repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StripeTarget {
    /// A fixed position within the repeat.
    Fixed(Point),
    /// The same position as all other pieces of this group in the same garment.
    Shared(u32),
}

/// A piece with everything the validator has to know about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    /// The original outline, after shrinkage. The grain line runs along x.
    pub outline: Outline,
    /// The copies that have to be placed.
    pub copies: Vec<RequiredCopy>,
    /// Allowed directions.
    pub orientation: OrientationRule,
    /// Pattern matching, if the piece needs it.
    pub stripe: Option<StripeRule>,
    /// The lowest fabric quality that this piece accepts.
    pub min_quality: u8,
}

/// An area of the fabric with reduced quality.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flaw {
    /// The area on the fabric.
    pub outline: Outline,
    /// Its quality; pieces that ask for more must stay out.
    pub quality: u8,
}

/// The cloth that the pieces lie on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fabric {
    /// Width that may be used, without the selvedges.
    pub usable_width: Um,
    /// Pattern repeat along the fabric, for checks.
    pub repeat_x: Option<Um>,
    /// Pattern repeat across the fabric, for lengthwise stripes and checks.
    pub repeat_y: Option<Um>,
    /// Areas with flaws.
    pub flaws: Vec<Flaw>,
}

/// Measures that apply to the whole marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    /// Deviation that is accepted in every length measurement. An overlap
    /// counts when its widest place is wider than this.
    pub tolerance: Um,
    /// Distance that has to remain between two pieces.
    pub min_gap: Um,
    /// Whether all pieces of one garment have to face the same direction.
    pub one_direction_per_garment: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            tolerance: Um(100),
            min_gap: Um::ZERO,
            one_direction_per_garment: false,
        }
    }
}

/// What a marker has to satisfy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerSpec {
    pieces: BTreeMap<PieceId, Piece>,
    fabric: Fabric,
    rules: Rules,
}

/// Why a specification cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SpecError {
    /// The usable width is not positive.
    #[error("the usable width has to be positive")]
    Width,
    /// A pattern repeat is not positive.
    #[error("the pattern repeat has to be positive")]
    Repeat,
    /// A tolerance, gap or tilt is negative.
    #[error("tolerance, gap and tilt cannot be negative")]
    Negative,
    /// Two required copies have the same number.
    #[error("copy {copy} of piece {} is listed twice", piece.0)]
    DuplicateCopy {
        /// The piece.
        piece: PieceId,
        /// The repeated number.
        copy: u32,
    },
}

impl MarkerSpec {
    /// Checks and stores the specification.
    ///
    /// # Errors
    ///
    /// Returns the first contradiction.
    pub fn new(
        pieces: BTreeMap<PieceId, Piece>,
        fabric: Fabric,
        rules: Rules,
    ) -> Result<Self, SpecError> {
        if fabric.usable_width <= Um::ZERO {
            return Err(SpecError::Width);
        }
        let repeats = [fabric.repeat_x, fabric.repeat_y];
        if repeats.iter().flatten().any(|r| *r <= Um::ZERO) {
            return Err(SpecError::Repeat);
        }
        if rules.tolerance < Um::ZERO
            || rules.min_gap < Um::ZERO
            || pieces.values().any(|p| p.orientation.max_tilt < 0)
        {
            return Err(SpecError::Negative);
        }
        for (&piece, p) in &pieces {
            let mut seen = BTreeSet::new();
            if let Some(c) = p.copies.iter().find(|c| !seen.insert(c.copy)) {
                return Err(SpecError::DuplicateCopy {
                    piece,
                    copy: c.copy,
                });
            }
        }
        Ok(Self {
            pieces,
            fabric,
            rules,
        })
    }

    /// The pieces by identifier.
    #[must_use]
    pub fn pieces(&self) -> &BTreeMap<PieceId, Piece> {
        &self.pieces
    }

    /// The fabric.
    #[must_use]
    pub fn fabric(&self) -> &Fabric {
        &self.fabric
    }

    /// The rules for the whole marker.
    #[must_use]
    pub fn rules(&self) -> Rules {
        self.rules
    }
}

/// One copy of a piece on the fabric. The outline is not repeated here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    /// The piece.
    pub piece: PieceId,
    /// Which copy of the piece.
    pub copy: u32,
    /// Where and how it lies.
    pub pose: Pose,
}

/// A layout that has not been judged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marker {
    /// Length of fabric that the marker takes.
    pub length: Um,
    /// The pieces on it.
    pub placements: Vec<Placement>,
}

/// A side of the fabric area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Edge {
    /// Where the marker starts.
    Start,
    /// Where the marker ends.
    End,
    /// The side with the smallest y.
    Lower,
    /// The side with the largest y.
    Upper,
}

/// A broken rule. Numbers refer to positions in [`Marker::placements`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Violation {
    /// The placement names a piece or copy that is not part of the order.
    Unexpected {
        /// The placement.
        placement: usize,
    },
    /// A copy was placed more than once.
    Repeated {
        /// The later placement.
        placement: usize,
    },
    /// A required copy is not on the marker.
    Missing {
        /// The piece.
        piece: PieceId,
        /// The copy.
        copy: u32,
    },
    /// The piece lies the wrong way round.
    WrongSide {
        /// The placement.
        placement: usize,
    },
    /// The direction is not allowed for this piece.
    Orientation {
        /// The placement.
        placement: usize,
    },
    /// Pieces of one garment face different directions.
    MixedDirection {
        /// The placement that differs from the first one of its garment.
        placement: usize,
        /// The garment.
        garment: u32,
    },
    /// The placed outline cannot be measured, for example because it is
    /// further away than the supported range.
    Unmeasurable {
        /// The placement.
        placement: usize,
    },
    /// The piece leaves the fabric.
    Outside {
        /// The placement.
        placement: usize,
        /// Over which side.
        edge: Edge,
        /// How far.
        by: Um,
    },
    /// Two pieces overlap.
    Overlap {
        /// The first placement.
        a: usize,
        /// The second placement.
        b: usize,
        /// The shared area in square millimetres.
        area_mm2: f64,
    },
    /// Two pieces are closer than the required gap.
    Gap {
        /// The first placement.
        a: usize,
        /// The second placement.
        b: usize,
        /// The measured distance.
        distance: Um,
    },
    /// The pattern of the fabric does not meet the matching point.
    Stripe {
        /// The placement.
        placement: usize,
        /// Deviation along the fabric.
        off_x: Um,
        /// Deviation across the fabric.
        off_y: Um,
    },
    /// The piece covers a flaw that it does not accept.
    Flaw {
        /// The placement.
        placement: usize,
        /// Position in [`Fabric::flaws`].
        flaw: usize,
    },
}

impl Violation {
    /// Whether the placement takes part in the violation.
    #[must_use]
    pub fn concerns(&self, index: usize) -> bool {
        match *self {
            Self::Missing { .. } => false,
            Self::Overlap { a, b, .. } | Self::Gap { a, b, .. } => a == index || b == index,
            Self::Unexpected { placement }
            | Self::Repeated { placement }
            | Self::WrongSide { placement }
            | Self::Orientation { placement }
            | Self::MixedDirection { placement, .. }
            | Self::Unmeasurable { placement }
            | Self::Outside { placement, .. }
            | Self::Stripe { placement, .. }
            | Self::Flaw { placement, .. } => placement == index,
        }
    }
}

/// A marker that satisfied every rule. Only [`validate`] creates it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidMarker {
    marker: Marker,
    doubled_area: i128,
    width: Um,
}

impl ValidMarker {
    /// The layout.
    #[must_use]
    pub fn marker(&self) -> &Marker {
        &self.marker
    }

    /// Share of the fabric that ends up in pieces, from 0 to 1.
    #[must_use]
    pub fn efficiency(&self) -> f64 {
        let fabric = self.marker.length.0 as f64 * self.width.0 as f64;
        if fabric > 0.0 {
            self.doubled_area as f64 / 2.0 / fabric
        } else {
            0.0
        }
    }
}

/// Finds the violations that one placement takes part in, with the same rules
/// as [`validate`]. It is much faster, because it compares the outline with its
/// neighbours only. Used while a piece is being dragged.
#[must_use]
pub fn violations_of(spec: &MarkerSpec, marker: &Marker, placement: usize) -> Vec<Violation> {
    let mut violations = Vec::new();
    let placed = check_placements(spec, marker, &mut violations);
    check_directions(spec, &placed, &mut violations);
    let own: Vec<Placed> = only_own(&placed, placement);
    check_containment(spec, marker.length, &own, &mut violations);
    check_stripes(spec, &placed, &mut violations);
    check_flaws(spec, &own, &mut violations);
    check_pairs(spec, &placed, Some(placement), &mut violations);
    violations.retain(|v| v.concerns(placement));
    violations
}

/// The smallest distance between two pieces, if any two are closer than
/// `limit`.
#[must_use]
pub fn smallest_gap(spec: &MarkerSpec, marker: &Marker, limit: Um) -> Option<Um> {
    let placed = check_placements(spec, marker, &mut Vec::new());
    let mut order: Vec<&Placed> = placed.iter().collect();
    order.sort_by_key(|p| (p.bounds.min.x, p.index));
    let mut smallest: Option<Um> = None;
    for (k, p) in order.iter().enumerate() {
        for q in order.iter().skip(k + 1) {
            let limit = smallest.unwrap_or(limit);
            if q.bounds.min.x > p.bounds.max.x + limit {
                break;
            }
            if near(p.bounds, q.bounds, limit) {
                let found = distance(&p.outline, &q.outline);
                if found < limit {
                    smallest = Some(found);
                }
            }
        }
    }
    smallest
}

/// A placement whose outline is known on the fabric.
#[derive(Clone)]
struct Placed<'a> {
    index: usize,
    piece: &'a Piece,
    garment: u32,
    pose: Pose,
    outline: Outline,
    bounds: Bounds,
}

/// Judges a marker.
///
/// # Errors
///
/// Returns every violation, in an order that depends only on the input.
pub fn validate(spec: &MarkerSpec, marker: Marker) -> Result<ValidMarker, Vec<Violation>> {
    let mut violations = Vec::new();
    let placed = check_placements(spec, &marker, &mut violations);
    check_directions(spec, &placed, &mut violations);
    check_containment(spec, marker.length, &placed, &mut violations);
    check_stripes(spec, &placed, &mut violations);
    check_flaws(spec, &placed, &mut violations);
    check_pairs(spec, &placed, None, &mut violations);

    if violations.is_empty() {
        let doubled_area = placed.iter().map(|p| p.outline.doubled_area()).sum();
        Ok(ValidMarker {
            marker,
            doubled_area,
            width: spec.fabric.usable_width,
        })
    } else {
        Err(violations)
    }
}

fn check_placements<'a>(
    spec: &'a MarkerSpec,
    marker: &Marker,
    violations: &mut Vec<Violation>,
) -> Vec<Placed<'a>> {
    let mut seen = BTreeSet::new();
    let mut placed = Vec::with_capacity(marker.placements.len());
    for (index, p) in marker.placements.iter().enumerate() {
        let required = spec
            .pieces
            .get(&p.piece)
            .and_then(|piece| Some((piece, piece.copies.iter().find(|c| c.copy == p.copy)?)));
        let Some((piece, copy)) = required else {
            violations.push(Violation::Unexpected { placement: index });
            continue;
        };
        if !seen.insert((p.piece, p.copy)) {
            violations.push(Violation::Repeated { placement: index });
        }
        if copy.mirrored.is_some_and(|m| m != p.pose.mirrored) {
            violations.push(Violation::WrongSide { placement: index });
        }
        if !piece.orientation.allows(p.pose.rotation) {
            violations.push(Violation::Orientation { placement: index });
        }
        match p.pose.apply_to(&piece.outline) {
            Ok(outline) => placed.push(Placed {
                index,
                piece,
                garment: copy.garment,
                pose: p.pose,
                bounds: outline.bounds(),
                outline,
            }),
            Err(_) => violations.push(Violation::Unmeasurable { placement: index }),
        }
    }
    for (&piece, p) in &spec.pieces {
        for c in &p.copies {
            if !seen.contains(&(piece, c.copy)) {
                violations.push(Violation::Missing {
                    piece,
                    copy: c.copy,
                });
            }
        }
    }
    placed
}

fn check_directions(spec: &MarkerSpec, placed: &[Placed], violations: &mut Vec<Violation>) {
    if !spec.rules.one_direction_per_garment {
        return;
    }
    let mut directions = BTreeMap::new();
    for p in placed {
        let direction = p.pose.rotation.nearest_quarter();
        if *directions.entry(p.garment).or_insert(direction) != direction {
            violations.push(Violation::MixedDirection {
                placement: p.index,
                garment: p.garment,
            });
        }
    }
}

fn check_containment(
    spec: &MarkerSpec,
    length: Um,
    placed: &[Placed],
    violations: &mut Vec<Violation>,
) {
    for p in placed {
        let excess = [
            (Edge::Start, -p.bounds.min.x),
            (Edge::End, p.bounds.max.x - length),
            (Edge::Lower, -p.bounds.min.y),
            (Edge::Upper, p.bounds.max.y - spec.fabric.usable_width),
        ];
        for (edge, by) in excess {
            if by > spec.rules.tolerance {
                violations.push(Violation::Outside {
                    placement: p.index,
                    edge,
                    by,
                });
            }
        }
    }
}

fn check_stripes(spec: &MarkerSpec, placed: &[Placed], violations: &mut Vec<Violation>) {
    let mut shared = BTreeMap::new();
    for p in placed {
        let Some(rule) = p.piece.stripe else { continue };
        let at = p.pose.apply(rule.reference);
        let target = match rule.target {
            StripeTarget::Fixed(target) => target,
            StripeTarget::Shared(group) => *shared.entry((p.garment, group)).or_insert(at),
        };
        let off_x = phase_error(at.x - target.x, spec.fabric.repeat_x);
        let off_y = phase_error(at.y - target.y, spec.fabric.repeat_y);
        if off_x > spec.rules.tolerance || off_y > spec.rules.tolerance {
            violations.push(Violation::Stripe {
                placement: p.index,
                off_x,
                off_y,
            });
        }
    }
}

/// Distance from the nearest multiple of the repeat.
fn phase_error(offset: Um, repeat: Option<Um>) -> Um {
    repeat.map_or(Um::ZERO, |repeat| {
        let rest = offset.0.rem_euclid(repeat.0);
        Um(rest.min(repeat.0 - rest))
    })
}

fn check_flaws(spec: &MarkerSpec, placed: &[Placed], violations: &mut Vec<Violation>) {
    for p in placed {
        for (flaw, f) in spec.fabric.flaws.iter().enumerate() {
            if f.quality < p.piece.min_quality
                && near(p.bounds, f.outline.bounds(), Um::ZERO)
                && overlap(&p.outline, &f.outline, spec.rules.tolerance).is_some()
            {
                violations.push(Violation::Flaw {
                    placement: p.index,
                    flaw,
                });
            }
        }
    }
}

/// The entry of one placement, on its own.
fn only_own<'a>(placed: &[Placed<'a>], placement: usize) -> Vec<Placed<'a>> {
    placed
        .iter()
        .filter(|p| p.index == placement)
        .cloned()
        .collect()
}

/// Compares all pairs, or only those with the placement `only`.
fn check_pairs(
    spec: &MarkerSpec,
    placed: &[Placed],
    only: Option<usize>,
    violations: &mut Vec<Violation>,
) {
    let Rules {
        tolerance, min_gap, ..
    } = spec.rules;
    let mut order: Vec<&Placed> = placed.iter().collect();
    order.sort_by_key(|p| (p.bounds.min.x, p.index));

    let mut found = Vec::new();
    for (k, p) in order.iter().enumerate() {
        for q in order.iter().skip(k + 1) {
            if q.bounds.min.x > p.bounds.max.x + min_gap {
                break;
            }
            let wanted = only.is_none_or(|o| o == p.index || o == q.index);
            if !wanted || !near(p.bounds, q.bounds, min_gap) {
                continue;
            }
            let (a, b) = (p.index.min(q.index), p.index.max(q.index));
            if let Some(area_mm2) = overlap(&p.outline, &q.outline, tolerance) {
                found.push((a, b, Violation::Overlap { a, b, area_mm2 }));
            } else if min_gap > tolerance {
                let distance = distance(&p.outline, &q.outline);
                if distance + tolerance < min_gap {
                    found.push((a, b, Violation::Gap { a, b, distance }));
                }
            }
        }
    }
    found.sort_by_key(|(a, b, _)| (*a, *b));
    violations.extend(found.into_iter().map(|(_, _, violation)| violation));
}

fn near(a: Bounds, b: Bounds, gap: Um) -> bool {
    a.min.x <= b.max.x + gap
        && b.min.x <= a.max.x + gap
        && a.min.y <= b.max.y + gap
        && b.min.y <= a.max.y + gap
}

/// The shared area in square millimetres, if the overlap is wider than the
/// tolerance at its widest place.
///
/// Shrinking the shared area by half the tolerance removes everything that is
/// not wider than the tolerance.
fn overlap(a: &Outline, b: &Outline, tolerance: Um) -> Option<f64> {
    let origin = a.bounds().min;
    let shared: MultiPolygon<f64> = polygon(a, origin).intersection(&polygon(b, origin));
    let area = shared.unsigned_area();
    if area <= 0.0 {
        return None;
    }
    let core = if tolerance > Um::ZERO {
        shared.buffer(-(tolerance.0 as f64) / 2.0)
    } else {
        shared
    };
    // One square micrometre is the resolution of the coordinates.
    (core.unsigned_area() >= 1.0).then_some(area / 1e6)
}

fn distance(a: &Outline, b: &Outline) -> Um {
    let origin = a.bounds().min;
    let distance: f64 = Euclidean.distance(&polygon(a, origin), &polygon(b, origin));
    Um(distance.round() as i64)
}

/// Converts to floating point near the origin, where it is most precise.
fn polygon(outline: &Outline, origin: Point) -> Polygon<f64> {
    let ring: LineString<f64> = outline
        .points()
        .iter()
        .map(|p| {
            coord! { x: (p.x - origin.x).0 as f64, y: (p.y - origin.y).0 as f64 }
        })
        .collect();
    Polygon::new(ring, Vec::new())
}
