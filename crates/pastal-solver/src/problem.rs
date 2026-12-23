//! The search problem: every copy that has to be placed, with the shapes of all
//! its allowed directions.

use jagua_rs::geometry::{
    fail_fast::SPSurrogateConfig,
    primitives::{Point as EnginePoint, SPolygon},
    shape_modification::{ShapeModifyMode, offset_shape},
};
use pastal_geom::{
    Outline, Point, Pose, Rotation, Um, simplify_outward,
    validator::{MarkerSpec, Piece, PieceId, Placement, StripeRule},
};
use rayon::prelude::*;

use crate::{
    SolveError, Start,
    lattice::{Garment, Group, Lattice, Matching, Phase, garments},
    layout::{Room, Spot},
};

/// Circles that stand for a shape when overlaps are measured. More circles are
/// drawn while less of the area is covered.
const CIRCLES: SPSurrogateConfig = SPSurrogateConfig {
    n_pole_limits: [(64, 0.0), (16, 0.8), (8, 0.9)],
    ff_pole_area_ratio: 0.5,
};

/// Largest amount by which a simplified outline may stick out, relative to the
/// diagonal of the piece, and in absolute terms.
const SIMPLIFY_RATIO: f64 = 0.001;
const SIMPLIFY_MAX: Um = Um(500);

/// Shapes are searched with their sides moved inwards by this many millimetres,
/// if the tolerance of the marker allows it. The engine treats touching sides
/// as a collision, and pieces that exactly fill the width have to fit.
const INSET: f64 = 0.02;

/// How far the corners of a widened shape may stick out, relative to the
/// distance by which it was widened.
const ROUNDING: f64 = 0.15;

/// A shape in one allowed direction, in millimetres. It is centred on the
/// origin, so that single-precision numbers keep their accuracy.
#[derive(Debug, Clone)]
pub(crate) struct Oriented {
    pub mirrored: bool,
    pub rotation: Rotation,
    pub shape: SPolygon,
    /// Where the origin of the piece lies in the coordinates of `shape`.
    pub origin: (f64, f64),
    /// Where the matching point lies in the coordinates of `shape`.
    pub reference: (f64, f64),
    /// The nearest quarter turn, from 0 to 3.
    pub quarter: usize,
}

impl Oriented {
    fn new(
        outline: &Outline,
        mirrored: bool,
        rotation: Rotation,
        (gap, inset): (Um, f64),
        stripe: Option<StripeRule>,
    ) -> Result<Self, SolveError> {
        let pose = Pose {
            mirrored,
            rotation,
            position: Point::default(),
        };
        let turned = pose.apply_to(outline).map_err(|_| SolveError::Shape)?;
        let bounds = turned.bounds();
        let center = (
            f64::midpoint(bounds.min.x.to_mm(), bounds.max.x.to_mm()),
            f64::midpoint(bounds.min.y.to_mm(), bounds.max.y.to_mm()),
        );
        let scale = |size: Um| (1.0 - 2.0 * inset / size.to_mm()).max(0.5);
        let scale = (scale(bounds.length()), scale(bounds.width()));
        let points = turned
            .points()
            .iter()
            .map(|p| {
                EnginePoint(
                    ((p.x.to_mm() - center.0) * scale.0) as f32,
                    ((p.y.to_mm() - center.1) * scale.1) as f32,
                )
            })
            .collect();
        let mut shape = SPolygon::new(points).map_err(|_| SolveError::Shape)?;
        if gap > Um::ZERO {
            let half = (gap.to_mm() / 2.0) as f32;
            shape = offset_shape(&shape, ShapeModifyMode::Inflate, half)
                .map_err(|_| SolveError::Shape)?;
            shape = with_fewer_points(&shape, half).unwrap_or(shape);
        }
        shape
            .generate_surrogate(CIRCLES)
            .map_err(|_| SolveError::Shape)?;
        Ok(Self {
            mirrored,
            rotation,
            shape,
            origin: (-center.0, -center.1),
            reference: stripe.map_or((0.0, 0.0), |rule| {
                let p = pose.apply(rule.reference);
                (p.x.to_mm() - center.0, p.y.to_mm() - center.1)
            }),
            quarter: usize::try_from(rotation.nearest_quarter().millidegrees() / 90_000)
                .unwrap_or(0),
        })
    }

    pub fn length(&self) -> f32 {
        self.shape.bbox().width()
    }

    pub fn width(&self) -> f32 {
        self.shape.bbox().height()
    }
}

/// One copy of a piece.
#[derive(Debug, Clone)]
pub(crate) struct Item {
    pub piece: PieceId,
    pub copy: u32,
    /// Index into [`Problem::shapes`].
    pub shapes: usize,
    /// The usable entries of that list: this copy may have to be mirrored.
    pub allowed: Vec<usize>,
    pub min_quality: u8,
    /// Index into [`Problem::garments`], if garments have to keep a direction.
    pub garment: Option<usize>,
    /// How the item has to meet the pattern of the fabric.
    pub matching: Option<Matching>,
    /// Where the item was in the marker that the search starts from.
    pub start: Option<Spot>,
    /// The placement that must not change.
    pub locked: Option<Placement>,
}

pub(crate) struct Zone {
    pub shape: SPolygon,
    pub quality: u8,
}

pub(crate) struct Problem {
    pub items: Vec<Item>,
    /// All directions per piece. Copies share them.
    pub shapes: Vec<Vec<Oriented>>,
    pub zones: Vec<Zone>,
    pub garments: Vec<Garment>,
    pub groups: Vec<Group>,
    pub lattice: Lattice,
    /// Usable width in millimetres, including the part of the gap that may
    /// hang over at both sides.
    pub width: f32,
    /// Half the gap between two pieces.
    pub margin: f32,
    /// Length of a marker that surely has room for everything.
    pub longest: f32,
    /// No marker can be shorter: the longest piece, or all areas together.
    pub shortest: f32,
    /// How far the sides of the shapes were moved inwards.
    pub inset: f32,
}

impl Problem {
    pub fn new(spec: &MarkerSpec, start: &Start) -> Result<Self, SolveError> {
        let gap = spec.rules().min_gap;
        let margin = (gap.to_mm() / 2.0) as f32;
        let width = spec.fabric().usable_width.to_mm() as f32 + 2.0 * margin;
        // Two insets meet between two pieces.
        let inset = INSET.min(spec.rules().tolerance.to_mm() / 4.0);
        let mut area = 0.0;
        let mut shortest = 0.0f32;
        let mut items = Vec::new();
        // The garment of each item.
        let mut numbers = Vec::new();
        let mut shapes = Vec::new();
        let mut longest = 0.0;
        let needed: Vec<_> = spec
            .pieces()
            .iter()
            .filter(|(_, piece)| !piece.copies.is_empty())
            .collect();
        // Preparing a shape takes milliseconds, and there may be hundreds.
        let prepared: Vec<Vec<Oriented>> = needed
            .par_iter()
            .map(|(_, piece)| directions_of(piece, width, (gap, inset)))
            .collect::<Result<_, _>>()?;
        for ((id, piece), mut directions) in needed.into_iter().zip(prepared) {
            // A locked piece may be tilted by any amount within the limit.
            for p in locked_placements(start).filter(|p| p.piece == *id) {
                let known =
                    |o: &Oriented| o.mirrored == p.pose.mirrored && o.rotation == p.pose.rotation;
                let rule = piece.orientation;
                let turns = [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270];
                let permitted = turns.iter().zip(rule.quarter_turns).any(|(turn, allowed)| {
                    allowed && p.pose.rotation.distance(*turn) <= rule.max_tilt
                });
                if !permitted {
                    return Err(SolveError::Locked);
                }
                if !directions.iter().any(known) {
                    let (mirrored, rotation) = (p.pose.mirrored, p.pose.rotation);
                    directions.push(Oriented::new(
                        &piece.outline,
                        mirrored,
                        rotation,
                        (gap, inset),
                        piece.stripe,
                    )?);
                }
            }
            for copy in &piece.copies {
                let allowed: Vec<usize> = directions
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| copy.mirrored.is_none_or(|m| m == o.mirrored))
                    .map(|(i, _)| i)
                    .collect();
                if allowed.is_empty() {
                    return Err(SolveError::DoesNotFit { piece: *id });
                }
                let lengths = allowed
                    .iter()
                    .filter_map(|i| directions.get(*i))
                    .map(Oriented::length);
                longest += lengths.clone().fold(0.0, f32::max);
                shortest = shortest.max(lengths.fold(f32::INFINITY, f32::min));
                area += piece.outline.area_mm2();
                items.push(Item {
                    piece: *id,
                    copy: copy.copy,
                    shapes: shapes.len(),
                    allowed,
                    min_quality: piece.min_quality,
                    garment: None,
                    matching: None,
                    start: None,
                    locked: None,
                });
                numbers.push(copy.garment);
            }
            shapes.push(directions);
        }
        let mut zones = Vec::new();
        for flaw in &spec.fabric().flaws {
            let points = flaw
                .outline
                .points()
                .iter()
                .map(|p| EnginePoint(p.x.to_mm() as f32, p.y.to_mm() as f32))
                .collect();
            let mut shape = SPolygon::new(points).map_err(|_| SolveError::Shape)?;
            shape
                .generate_surrogate(CIRCLES)
                .map_err(|_| SolveError::Shape)?;
            // Every flaw may push the pieces behind it once.
            longest += shape.bbox().width().max(0.0) + shape.bbox().x_max.max(0.0);
            zones.push(Zone {
                shape,
                quality: flaw.quality,
            });
        }
        let mut problem = Self {
            items,
            shapes,
            zones,
            garments: Vec::new(),
            groups: Vec::new(),
            lattice: Lattice::new(spec.fabric()),
            width,
            margin,
            longest,
            shortest: shortest.max((area / spec.fabric().usable_width.to_mm() * 0.999) as f32),
            inset: inset as f32,
        };
        problem.begin_with(start);
        problem.match_pattern(spec, &numbers)?;
        if spec.rules().one_direction_per_garment {
            problem.garments = garments(&mut problem.items, &problem.shapes, &numbers)?;
        }
        problem.check_phases()?;
        // Every matched piece, and every flaw, may leave up to one repeat.
        let matched = problem
            .items
            .iter()
            .filter(|i| i.matching.is_some())
            .count();
        if let (Some(repeat), true) = (problem.lattice.repeat.0, matched > 0) {
            problem.longest += repeat as f32 * (matched * (1 + problem.zones.len())) as f32;
        }
        Ok(problem)
    }

    /// Takes over the positions of an existing marker.
    fn begin_with(&mut self, start: &Start) {
        let Some(marker) = &start.marker else {
            return;
        };
        for index in 0..self.items.len() {
            let (piece, copy) = (self.items[index].piece, self.items[index].copy);
            let mut placements = marker.placements.iter();
            let Some(p) = placements.find(|p| p.piece == piece && p.copy == copy) else {
                continue;
            };
            let shapes = &self.shapes[self.items[index].shapes];
            // The user may have tilted the piece; the closest direction is
            // good enough unless the piece is locked.
            let nearest = self.items[index]
                .allowed
                .iter()
                .copied()
                .min_by_key(|direction| {
                    let o = &shapes[*direction];
                    let side = o.mirrored != p.pose.mirrored;
                    (side, o.rotation.distance(p.pose.rotation))
                });
            let Some(direction) = nearest else {
                continue;
            };
            let origin = shapes[direction].origin;
            let center = |position: Um, origin: f64| {
                (position.to_mm() - origin + f64::from(self.margin)) as f32
            };
            let spot = Spot {
                direction,
                x: center(p.pose.position.x, origin.0),
                y: center(p.pose.position.y, origin.1),
            };
            let item = &mut self.items[index];
            item.start = Some(spot);
            if start.locked.contains(&(piece, copy)) {
                item.locked = Some(*p);
                item.allowed = vec![direction];
                let end = spot.x + self.shapes[item.shapes][direction].shape.bbox().x_max;
                self.shortest = self.shortest.max(end);
                self.longest += end.max(0.0);
            }
        }
    }

    /// Where the centre of an item may be across the fabric.
    pub fn room_across(&self, item: usize, direction: usize) -> (f32, f32) {
        let bounds = self.oriented(item, direction).shape.bbox();
        let low = -bounds.y_min;
        (low, (self.width - bounds.y_max).max(low))
    }

    /// The directions of an item that keep the direction of its garment.
    pub fn directions(&self, item: usize, quarter: usize) -> &[usize] {
        let item = &self.items[item];
        match item.garment {
            Some(garment) => {
                let garment = &self.garments[garment];
                garment
                    .directions
                    .get(&(item.shapes, item.copy, quarter))
                    .map_or(&[], Vec::as_slice)
            }
            None => &item.allowed,
        }
    }

    /// The closest position in the room where the item meets the pattern.
    pub fn snap(&self, item: usize, spot: Spot, phase: Option<Phase>, room: Room) -> Option<Spot> {
        let Some(phase) = phase else {
            return Some(spot);
        };
        let reference = self.oriented(item, spot.direction).reference;
        Some(Spot {
            x: phase.x.snap(spot.x, reference.0, room.x)?,
            y: phase.y.snap(spot.y, reference.1, room.y)?,
            ..spot
        })
    }

    /// The shape of an item in one direction. Both indices come from this
    /// problem, so the lookup cannot fail.
    pub fn oriented(&self, item: usize, direction: usize) -> &Oriented {
        &self.shapes[self.items[item].shapes][direction]
    }

    /// The placement for a shape whose centre lies at `(x, y)` in the strip.
    pub fn placement(&self, item: usize, direction: usize, x: f32, y: f32) -> Placement {
        if let Some(locked) = self.items[item].locked {
            return locked;
        }
        let oriented = self.oriented(item, direction);
        let margin = f64::from(self.margin);
        let grid = |center: f32, origin: f64| {
            ((f64::from(center) - margin + origin) * 1_000.0).round() as i64
        };
        Placement {
            piece: self.items[item].piece,
            copy: self.items[item].copy,
            pose: Pose {
                mirrored: oriented.mirrored,
                rotation: oriented.rotation,
                position: Point::new(grid(x, oriented.origin.0), grid(y, oriented.origin.1)),
            },
        }
    }
}

/// Moving the sides outwards rounds every corner with many points, which makes
/// all collision tests slow. The simple outline lies around the exact one, so
/// the gap never gets smaller.
fn with_fewer_points(shape: &SPolygon, distance: f32) -> Option<SPolygon> {
    let points = shape
        .vertices()
        .iter()
        .map(|p| {
            Some(Point {
                x: Um::from_mm_f64(p.0.into()).ok()?,
                y: Um::from_mm_f64(p.1.into()).ok()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let tolerance = Um((f64::from(distance) * ROUNDING * 1_000.0) as i64);
    let simple = simplify_outward(&Outline::new(points).ok()?, tolerance);
    let points = simple.points().iter();
    let points = points.map(|p| EnginePoint(p.x.to_mm() as f32, p.y.to_mm() as f32));
    SPolygon::new(points.collect()).ok()
}

fn locked_placements(start: &Start) -> impl Iterator<Item = &Placement> {
    let placements = start.marker.iter().flat_map(|m| &m.placements);
    placements.filter(|p| start.locked.contains(&(p.piece, p.copy)))
}

/// The shapes of a piece in all directions in which it fits on the fabric.
fn directions_of(
    piece: &Piece,
    width: f32,
    distances: (Um, f64),
) -> Result<Vec<Oriented>, SolveError> {
    let bounds = piece.outline.bounds();
    let diagonal = bounds.length().to_mm().hypot(bounds.width().to_mm());
    let tolerance = Um((diagonal * SIMPLIFY_RATIO * 1_000.0) as i64).min(SIMPLIFY_MAX);
    let simple = simplify_outward(&piece.outline, tolerance);
    let mut wanted = Vec::new();
    for mirrored in [false, true] {
        let mut copies = piece.copies.iter();
        if copies.any(|c| c.mirrored.is_none_or(|m| m == mirrored)) {
            let rule = piece.orientation;
            wanted.extend(rotations(rule.quarter_turns, rule.max_tilt).map(|r| (mirrored, r)));
        }
    }
    let shapes: Vec<Option<Oriented>> = wanted
        .into_par_iter()
        .map(|(mirrored, rotation)| {
            // The simplified outline must not make a piece too wide.
            for outline in [&simple, &piece.outline] {
                let oriented = Oriented::new(outline, mirrored, rotation, distances, piece.stripe)?;
                if oriented.width() <= width {
                    return Ok(Some(oriented));
                }
            }
            Ok(None)
        })
        .collect::<Result<_, SolveError>>()?;
    Ok(shapes.into_iter().flatten().collect())
}

/// Quarter turns, and five steps within the tilt if one is allowed.
fn rotations(quarters: [bool; 4], tilt: i32) -> impl Iterator<Item = Rotation> {
    // At 45 degrees the nearest quarter turn would be another one.
    let tilt = tilt.min(44_999);
    let tilts = if tilt == 0 {
        vec![0]
    } else {
        vec![0, -tilt, -tilt / 2, tilt / 2, tilt]
    };
    (0..4)
        .zip(quarters)
        .filter(|(_, allowed)| *allowed)
        .flat_map(move |(i, _)| {
            tilts
                .clone()
                .into_iter()
                .map(move |t| Rotation::from_millidegrees(i * 90_000 + t))
        })
}
