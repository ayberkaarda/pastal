//! Time for a fixed number of moves. The work is the same in every run, so a
//! change in time is a change in speed.
#![allow(missing_docs, clippy::expect_used)]

use std::{collections::BTreeMap, hint::black_box, sync::atomic::AtomicBool, time::Duration};

use criterion::{Criterion, criterion_group, criterion_main};
use pastal_geom::{
    Outline, Point, Um,
    validator::{Fabric, MarkerSpec, OrientationRule, Piece, PieceId, RequiredCopy, Rules},
};
use pastal_solver::{Budget, Options, solve};

/// `garments` times a front, a back, two sleeves and a collar.
fn shirts(garments: u32) -> MarkerSpec {
    let shapes: [(&[(i32, i32)], u32); 4] = [
        (
            &[
                (0, 0),
                (700, 0),
                (700, 180),
                (560, 250),
                (480, 260),
                (0, 260),
            ],
            2,
        ),
        (
            &[(0, 0), (720, 0), (720, 200), (580, 270), (0, 270), (0, 130)],
            1,
        ),
        (
            &[
                (0, 60),
                (420, 0),
                (560, 150),
                (560, 260),
                (420, 410),
                (0, 350),
            ],
            2,
        ),
        (&[(0, 0), (380, 10), (400, 80), (190, 60), (0, 80)], 2),
    ];
    let pieces: BTreeMap<_, _> = (0..)
        .map(PieceId)
        .zip(shapes.map(|(points, per_garment)| {
            let points = points.iter().map(|&(x, y)| Point::from_mm(x, y)).collect();
            Piece {
                outline: Outline::new(points).expect("the outline is simple"),
                copies: (0..garments * per_garment)
                    .map(|copy| RequiredCopy {
                        copy,
                        garment: copy / per_garment,
                        mirrored: Some(copy % per_garment == 1),
                    })
                    .collect(),
                orientation: OrientationRule::TWO_WAY,
                stripe: None,
                min_quality: 0,
            }
        }))
        .collect();
    let fabric = Fabric {
        usable_width: Um::from_mm(1_500),
        repeat_x: None,
        repeat_y: None,
        flaws: vec![],
    };
    MarkerSpec::new(pieces, fabric, Rules::default()).expect("the specification is consistent")
}

fn moves(c: &mut Criterion) {
    let mut group = c.benchmark_group("solve");
    group
        .sample_size(10)
        .measurement_time(Duration::from_secs(5));
    for garments in [2, 14] {
        let spec = shirts(garments);
        let options = Options {
            seed: 1,
            restarts: 1,
            budget: Budget::Moves(1_000),
        };
        group.bench_function(format!("{} pieces, 1000 moves", garments * 7), |b| {
            b.iter(|| solve(black_box(&spec), options, &AtomicBool::new(false), &|_| {}));
        });
    }
    group.finish();
}

criterion_group!(benches, moves);
criterion_main!(benches);
