//! All items on the fabric. Overlaps are allowed here; the search removes them.

use jagua_rs::{
    collision_detection::{
        CDEConfig, CDEngine,
        hazards::{
            HazKey, Hazard, HazardEntity, collector::BasicHazardCollector, filter::HazardFilter,
        },
    },
    geometry::{
        Transformation,
        fail_fast::SPSurrogateConfig,
        geo_enums::GeoPosition,
        geo_traits::{Transformable, TransformableFrom},
        primitives::{Circle, Rect, SPolygon},
    },
};

use crate::{SolveError, problem::Problem};

/// What a shape can collide with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Entity {
    /// The engine wants an outside. Positions are always chosen inside, so it
    /// is never asked for.
    Outside,
    Item(u32),
    Zone(u32),
}

impl HazardEntity for Entity {
    fn scope(&self) -> GeoPosition {
        match self {
            Self::Outside => GeoPosition::Exterior,
            _ => GeoPosition::Interior,
        }
    }
}

/// The direction and the centre of an item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spot {
    pub direction: usize,
    pub x: f32,
    pub y: f32,
}

/// Ranges for the centre of a shape.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Room {
    pub x: (f32, f32),
    pub y: (f32, f32),
}

struct Relevant<'a> {
    problem: &'a Problem,
    item: usize,
}

impl HazardFilter<Entity> for Relevant<'_> {
    fn is_irrelevant(&self, _: HazKey, entity: &Entity) -> bool {
        match entity {
            Entity::Outside => true,
            Entity::Item(i) => *i as usize == self.item,
            Entity::Zone(i) => {
                self.problem.zones[*i as usize].quality >= self.problem.items[self.item].min_quality
            }
        }
    }
}

/// Reusable memory for one worker.
pub(crate) struct Scratch {
    /// One movable copy of every shape, by piece and direction.
    shapes: Vec<Vec<SPolygon>>,
    found: BasicHazardCollector<Entity>,
}

impl Scratch {
    pub fn new(problem: &Problem) -> Self {
        Self {
            shapes: problem
                .shapes
                .iter()
                .map(|list| list.iter().map(|o| o.shape.clone()).collect())
                .collect(),
            found: BasicHazardCollector::default(),
        }
    }
}

pub(crate) struct Layout<'a> {
    pub problem: &'a Problem,
    /// Current length of the strip in millimetres.
    pub length: f32,
    pub spots: Vec<Option<Spot>>,
    keys: Vec<Option<HazKey>>,
    engine: CDEngine<Entity>,
}

impl<'a> Layout<'a> {
    pub fn new(problem: &'a Problem) -> Result<Self, SolveError> {
        // Large enough for ever. Shrinking the strip only narrows the ranges.
        let side = problem.longest.max(problem.width) * 2.0 + 1_000.0;
        let square = Rect::try_new(-side, -side, side, side).map_err(|_| SolveError::Shape)?;
        let outside = SPolygon::try_from(square).map_err(|_| SolveError::Shape)?;
        let mut hazards = vec![Hazard::new(Entity::Outside, outside.into())];
        for (i, zone) in (0..).zip(&problem.zones) {
            // Zones are given in fabric coordinates, without the margin.
            let moved = zone
                .shape
                .transform_clone(&Transformation::from_translation((
                    problem.margin,
                    problem.margin,
                )));
            hazards.push(Hazard::new(Entity::Zone(i), moved.into()));
        }
        let config = CDEConfig {
            item_surrogate_config: SPSurrogateConfig::none(),
        };
        Ok(Self {
            problem,
            length: problem.longest,
            spots: vec![None; problem.items.len()],
            keys: vec![None; problem.items.len()],
            engine: CDEngine::new(square, hazards, config),
        })
    }

    pub fn room(&self, item: usize, direction: usize) -> Room {
        let bounds = self.problem.oriented(item, direction).shape.bbox();
        // A strip that is too short for the shape leaves a single position.
        let range = |low: f32, high: f32| (low, high.max(low));
        Room {
            x: range(-bounds.x_min, self.length - bounds.x_max),
            y: self.problem.room_across(item, direction),
        }
    }

    pub fn place(&mut self, item: usize, spot: Spot) {
        self.remove(item);
        let shape = self
            .problem
            .oriented(item, spot.direction)
            .shape
            .transform_clone(&Transformation::from_translation((spot.x, spot.y)));
        let entity = Entity::Item(item as u32);
        self.engine
            .register_hazard(Hazard::new(entity, shape.into()));
        self.keys[item] = self.engine.haz_key(&entity);
        self.spots[item] = Some(spot);
    }

    pub fn remove(&mut self, item: usize) {
        if let Some(key) = self.keys[item].take() {
            self.engine.deregister_hazard_by_key(key);
        }
        self.spots[item] = None;
    }

    /// Whether the item would touch anything at this position.
    pub fn collides(&self, item: usize, spot: Spot, scratch: &mut Scratch) -> bool {
        let shape = moved(self.problem, item, spot, scratch);
        let filter = Relevant {
            problem: self.problem,
            item,
        };
        self.engine.detect_poly_collision(shape, &filter)
    }

    /// Reports every collision of the item at this position with the measured
    /// overlap, until `visit` returns `true`. Returns whether it did.
    pub fn overlaps(
        &self,
        item: usize,
        spot: Spot,
        scratch: &mut Scratch,
        mut visit: impl FnMut(Entity, f32) -> bool,
    ) -> bool {
        let list = self.problem.items[item].shapes;
        let shape = &mut scratch.shapes[list][spot.direction];
        shape.transform_from(
            &self.problem.oriented(item, spot.direction).shape,
            &Transformation::from_translation((spot.x, spot.y)),
        );
        let filter = Relevant {
            problem: self.problem,
            item,
        };
        let found = &mut scratch.found;
        found.clear();
        let mut visit = |entity: Entity| {
            let other = match entity {
                Entity::Outside => return false,
                Entity::Item(i) => self.shape_of(i as usize),
                Entity::Zone(i) => Some(&self.problem.zones[i as usize].shape),
            };
            other.is_some_and(|other| visit(entity, overlap(shape, other)))
        };
        // The circles find deep overlaps cheaply, the outline finds the rest.
        self.engine
            .collect_surrogate_collisions_until(shape, &filter, found, &mut visit)
            || self
                .engine
                .collect_poly_collisions_until(shape, &filter, found, &mut visit)
    }

    fn shape_of(&self, item: usize) -> Option<&SPolygon> {
        let hazard = self.engine.hazard(self.keys[item]?)?;
        Some(hazard.shape())
    }

    /// The end of the last piece.
    pub fn used_length(&self) -> f32 {
        self.spots
            .iter()
            .enumerate()
            .filter_map(|(i, spot)| {
                let spot = (*spot)?;
                Some(spot.x + self.problem.oriented(i, spot.direction).shape.bbox().x_max)
            })
            .fold(0.0, f32::max)
    }
}

fn moved<'s>(problem: &Problem, item: usize, spot: Spot, scratch: &'s mut Scratch) -> &'s SPolygon {
    let shape = &mut scratch.shapes[problem.items[item].shapes][spot.direction];
    shape.transform_from(
        &problem.oriented(item, spot.direction).shape,
        &Transformation::from_translation((spot.x, spot.y)),
    );
    shape
}

/// How badly two colliding shapes overlap.
///
/// Both are replaced by circles inside them. Each pair of circles adds its
/// depth times the smaller radius. Pairs that do not touch still add a little,
/// less with growing distance, so that the search always feels a direction.
/// This follows the overlap proxy of Gardeyn, Vanden Berghe and Wauters.
fn overlap(a: &SPolygon, b: &SPolygon) -> f32 {
    let soft = a.diameter().max(b.diameter()) * 0.01;
    let mut sum = 0.0;
    for p in &a.surrogate().poles {
        for q in &b.surrogate().poles {
            sum += depth(p, q, soft) * p.radius.min(q.radius);
        }
    }
    let size = (a.surrogate().convex_hull_area * b.surrogate().convex_hull_area)
        .sqrt()
        .sqrt();
    (sum + soft * soft).sqrt() * size
}

/// Written without branches and without `hypot`: this is the innermost loop.
fn depth(p: &Circle, q: &Circle, soft: f32) -> f32 {
    let (dx, dy) = (p.center.0 - q.center.0, p.center.1 - q.center.1);
    let depth = p.radius + q.radius - (dx * dx + dy * dy).sqrt();
    let faded = soft * soft / (2.0 * soft - depth.min(soft));
    if depth >= soft { depth } else { faded }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use std::collections::BTreeMap;

    use pastal_geom::{
        Outline, Point, Um,
        validator::{
            Fabric, Marker, MarkerSpec, OrientationRule, Piece, PieceId, RequiredCopy, Rules,
            Violation, validate,
        },
    };
    use proptest::prelude::*;

    use super::*;

    /// An arrow with a deep dent, so that bounding boxes and convex hulls do
    /// not decide the question.
    fn arrow() -> MarkerSpec {
        let outline = Outline::new(
            [(0, 0), (300, 100), (0, 200), (100, 100)]
                .map(|(x, y)| Point::from_mm(x, y))
                .to_vec(),
        )
        .expect("the outline is simple");
        let piece = Piece {
            outline,
            copies: (0..2)
                .map(|copy| RequiredCopy {
                    copy,
                    garment: 0,
                    mirrored: None,
                })
                .collect(),
            orientation: OrientationRule {
                quarter_turns: [true; 4],
                max_tilt: 3_000,
            },
            stripe: None,
            min_quality: 0,
        };
        let fabric = Fabric {
            usable_width: Um::from_mm(500),
            repeat_x: None,
            repeat_y: None,
            flaws: vec![],
        };
        MarkerSpec::new(
            BTreeMap::from([(PieceId(0), piece)]),
            fabric,
            Rules::default(),
        )
        .expect("the specification is consistent")
    }

    /// The engine and the validator share no code. Whatever the engine
    /// calls free has to be free for the validator as well, and a clear
    /// overlap has to be seen by both.
    #[test]
    fn engine_and_validator_agree() {
        let spec = arrow();
        let problem = Problem::new(&spec, &crate::Start::default()).expect("the pieces fit");
        let scratch = std::cell::RefCell::new(Scratch::new(&problem));
        proptest!(ProptestConfig::with_cases(2_000), |(
            a in (0usize..40, 0.0f32..1.0, 0.0f32..1.0),
            b in (0usize..40, 0.0f32..1.0, 0.0f32..1.0),
        )| {
            let mut layout = Layout::new(&problem).expect("the engine accepts the strip");
            let mut scratch = scratch.borrow_mut();
            layout.length = 600.0;
            let spot = |item: usize, (direction, x, y): (usize, f32, f32), layout: &Layout<'_>| {
                let direction = direction % problem.items[item].allowed.len();
                let room = layout.room(item, direction);
                Spot {
                    direction,
                    x: room.x.0 + x * (room.x.1 - room.x.0),
                    y: room.y.0 + y * (room.y.1 - room.y.0),
                }
            };
            let (a, b) = (spot(0, a, &layout), spot(1, b, &layout));
            layout.place(0, a);
            let collides = layout.collides(1, b, &mut scratch);
            let mut measured = 0.0;
            layout.overlaps(1, b, &mut scratch, |_, overlap| {
                measured += overlap;
                false
            });
            prop_assert_eq!(collides, measured > 0.0);

            let marker = Marker {
                length: Um::from_mm(600),
                placements: [(0, a), (1, b)]
                    .map(|(i, s)| problem.placement(i, s.direction, s.x, s.y))
                    .to_vec(),
            };
            match validate(&spec, marker) {
                // The search uses outlines that are up to 0.3 mm larger, and it
                // ignores the tolerance. It may only err on the safe side.
                Ok(_) => {}
                Err(violations) => {
                    let overlap = matches!(violations.as_slice(), [Violation::Overlap { .. }]);
                    prop_assert!(overlap, "{violations:?}");
                    prop_assert!(collides);
                }
            }
            });
    }
}
