//! How fast a search stops. Alone in this file, because searches of other
//! tests would share its threads and be measured as well.
#![allow(clippy::expect_used)]

use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use pastal_geom::{
    Outline, Point, Um,
    validator::{Fabric, MarkerSpec, OrientationRule, Piece, PieceId, RequiredCopy, Rules},
};
use pastal_solver::{Budget, Options, solve};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// One hundred pieces of four kinds.
fn spec() -> MarkerSpec {
    let kinds: [(&[(i32, i32)], u32); 4] = [
        (
            &[
                (0, 0),
                (600, 0),
                (600, 250),
                (350, 250),
                (350, 500),
                (0, 500),
            ],
            20,
        ),
        (&[(0, 0), (500, 60), (500, 200), (0, 330)], 40),
        (&[(0, 0), (400, 0), (400, 70), (0, 70)], 20),
        (&[(0, 0), (120, 0), (140, 70), (60, 140), (0, 100)], 20),
    ];
    let pieces = kinds.map(|(points, copies)| {
        let points = points.iter().map(|&(x, y)| Point::from_mm(x, y));
        Piece {
            outline: Outline::new(points.collect()).expect("the outline is simple"),
            copies: (0..copies)
                .map(|copy| RequiredCopy {
                    copy,
                    garment: copy,
                    mirrored: None,
                })
                .collect(),
            orientation: OrientationRule::TWO_WAY,
            stripe: None,
            min_quality: 5,
        }
    });
    let fabric = Fabric {
        usable_width: Um::from_mm(1_500),
        repeat_x: None,
        repeat_y: None,
        flaws: Vec::new(),
    };
    let pieces = (0..).map(PieceId).zip(pieces).collect();
    MarkerSpec::new(pieces, fabric, Rules::default()).expect("the specification is consistent")
}

#[test]
fn a_running_search_stops_within_200_milliseconds() -> TestResult {
    let spec = spec();
    let cancel = AtomicBool::new(false);
    let options = Options {
        seed: 1,
        restarts: 2,
        budget: Budget::Time(Duration::from_secs(60)),
    };
    let (waited, result) = thread::scope(|scope| {
        let search = scope.spawn(|| solve(&spec, options, &cancel, &|_| {}));
        thread::sleep(Duration::from_millis(2_500));
        assert!(!search.is_finished());
        let start = Instant::now();
        cancel.store(true, Ordering::Relaxed);
        let result = search.join();
        (start.elapsed(), result)
    });
    result.map_err(|_| "the search panicked")??;
    assert!(waited < Duration::from_millis(200), "{waited:?}");
    Ok(())
}
