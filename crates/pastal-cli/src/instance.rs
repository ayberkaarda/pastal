//! Benchmark instances in the JSON format of `jagua-rs` and `sparrow`.

use std::collections::BTreeMap;

use pastal_geom::{
    CleanError, CleanOptions, RawPath, RawPoint, Um, clean,
    validator::{
        Fabric, MarkerSpec, OrientationRule, Piece, PieceId, RequiredCopy, Rules, SpecError,
    },
};
use serde::Deserialize;
use thiserror::Error;

/// The strip is scaled to this width, because the instances have no unit.
const WIDTH_MM: f64 = 1_000.0;

#[derive(Debug, Deserialize)]
struct Instance {
    name: String,
    items: Vec<Item>,
    strip_height: f64,
}

#[derive(Debug, Deserialize)]
struct Item {
    id: u32,
    demand: u32,
    orientation: Orientation,
    shape: Shape,
}

#[derive(Debug, Deserialize)]
struct Orientation {
    rotation: Turns,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
enum Turns {
    Discrete { angles: Vec<f64> },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
enum Shape {
    SimplePolygon(Vec<(f64, f64)>),
}

/// An instance that can be solved and judged.
pub struct Loaded {
    pub name: String,
    pub spec: MarkerSpec,
    /// Instance units per millimetre.
    pub scale: f64,
}

#[derive(Debug, Error)]
pub enum InstanceError {
    #[error("the file is not an instance: {0}")]
    Json(#[from] serde_json::Error),
    #[error("item {0} may turn by an angle that is not a quarter turn")]
    Angle(u32),
    #[error("item {id}: {source}")]
    Outline { id: u32, source: CleanError },
    #[error(transparent)]
    Spec(#[from] SpecError),
}

pub fn load(json: &str) -> Result<Loaded, InstanceError> {
    let instance: Instance = serde_json::from_str(json)?;
    let to_mm = WIDTH_MM / instance.strip_height;
    let mut pieces = BTreeMap::new();
    for item in instance.items {
        let Shape::SimplePolygon(points) = item.shape;
        let path = RawPath {
            points: points
                .iter()
                .map(|(x, y)| RawPoint {
                    x: x * to_mm,
                    y: y * to_mm,
                })
                .collect(),
            closed: true,
        };
        let cleaned =
            clean(&[path], CleanOptions::default()).map_err(|source| InstanceError::Outline {
                id: item.id,
                source,
            })?;
        let Turns::Discrete { angles } = item.orientation.rotation;
        let mut quarter_turns = [false; 4];
        for angle in angles {
            let index = [0.0, 90.0, 180.0, 270.0].iter().position(|a| *a == angle);
            *index
                .and_then(|i| quarter_turns.get_mut(i))
                .ok_or(InstanceError::Angle(item.id))? = true;
        }
        pieces.insert(
            PieceId(item.id),
            Piece {
                outline: cleaned.outline,
                copies: (0..item.demand)
                    .map(|copy| RequiredCopy {
                        copy,
                        garment: copy,
                        mirrored: Some(false),
                    })
                    .collect(),
                orientation: OrientationRule {
                    quarter_turns,
                    max_tilt: 0,
                },
                stripe: None,
                min_quality: 0,
            },
        );
    }
    let fabric = Fabric {
        usable_width: Um::from_mm_f64(WIDTH_MM).unwrap_or(Um::ZERO),
        repeat_x: None,
        repeat_y: None,
        flaws: vec![],
    };
    Ok(Loaded {
        name: instance.name,
        spec: MarkerSpec::new(pieces, fabric, Rules::default())?,
        scale: 1.0 / to_mm,
    })
}
