//! Properties that have to hold for every input.

use pastal_geom::Outline;
use pastal_geom::Point;
use pastal_io::dxf::{Answers, Unit, import_dxf};
use proptest::prelude::*;

use crate::{
    defects::defects,
    import,
    writer::{Dxf, Pattern},
};

/// Corners around a centre at random distances, in millimetres.
fn star() -> impl Strategy<Value = Vec<(f64, f64)>> {
    prop::collection::vec((0.2f64..1.0, 60.0f64..400.0), 3..30).prop_map(|corners| {
        let total: f64 = corners.iter().map(|c| c.0).sum();
        let mut angle = 0.0f64;
        corners
            .iter()
            .map(|(step, radius)| {
                angle += step / total * std::f64::consts::TAU;
                (radius * angle.cos(), radius * angle.sin())
            })
            .collect()
    })
}

fn unit() -> impl Strategy<Value = Unit> {
    prop::sample::select(Unit::ALL.to_vec())
}

/// Puts random bytes into a valid file or cuts parts out of it.
fn damaged() -> impl Strategy<Value = Vec<u8>> {
    let files: Vec<Vec<u8>> = defects().into_iter().map(|d| d.bytes).collect();
    let edit = (
        any::<prop::sample::Index>(),
        0..60usize,
        prop_oneof![
            prop::collection::vec(any::<u8>(), 0..6),
            prop::sample::select(vec![
                b"nan".to_vec(),
                b"-1e999".to_vec(),
                b"1e9".to_vec(),
                b"0\nEOF\n".to_vec(),
                b"POLYLINE".to_vec(),
                b"SPLINE".to_vec(),
                b"ELLIPSE".to_vec(),
                b"\n".to_vec(),
            ]),
        ],
    );
    (
        prop::sample::select(files),
        prop::collection::vec(edit, 1..8),
    )
        .prop_map(|(mut bytes, edits)| {
            for (index, length, new) in edits {
                if bytes.is_empty() {
                    break;
                }
                let start = index.index(bytes.len());
                let end = (start + length).min(bytes.len());
                bytes.splice(start..end, new);
            }
            bytes
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn writing_and_reading_keeps_the_area(
        corners in star(),
        unit in unit(),
        turn in 0.0f64..360.0,
        reversed in any::<bool>(),
    ) {
        let grid = corners
            .iter()
            .map(|(x, y)| Point::new((x * 1e3).round() as i64, (y * 1e3).round() as i64))
            .collect();
        let Ok(original) = Outline::new(grid) else {
            return Ok(());
        };
        let (sin, cos) = turn.to_radians().sin_cos();
        let place = |(x, y): (f64, f64)| {
            let scale = unit.in_mm();
            ((x * cos - y * sin) / scale, (x * sin + y * cos) / scale)
        };
        let mut drawn: Vec<_> = corners.iter().map(|c| place(*c)).map(|(x, y)| (x, y, 0.0)).collect();
        if reversed {
            drawn.reverse();
        }
        let mut piece = Dxf::default();
        piece
            .polyline(1, true, &drawn)
            .line(7, place((-500.0, 0.0)), place((500.0, 0.0)));
        let mut pattern = Pattern::new(&[]);
        pattern.block("P", &piece);

        let report = import(pattern.write().as_bytes(), Some(unit));
        let report = report.map_err(|e| TestCaseError::fail(e.to_string()))?;
        prop_assert_eq!(&report.rejected, &[]);
        let read = &report.pieces[0].outline;
        prop_assert_eq!(read.points().len(), original.points().len());
        // The file has four decimals and the grid has micrometres.
        let perimeter: f64 = original
            .edges()
            .map(|(a, b)| ((a.x - b.x).to_mm()).hypot((a.y - b.y).to_mm()))
            .sum();
        let slack = perimeter * 0.004;
        prop_assert!((read.area_mm2() - original.area_mm2()).abs() <= slack);
        // The grain line may have been drawn in either direction.
        let (a, b) = (read.bounds(), original.bounds());
        prop_assert!((a.length() - b.length()).abs().to_mm() <= 0.05);
        prop_assert!((a.width() - b.width()).abs().to_mm() <= 0.05);
    }

    #[test]
    fn damaged_files_never_panic(bytes in damaged(), unit in prop::option::of(unit())) {
        let _ = import_dxf(&bytes, &Answers { unit, ..Answers::default() });
    }
}
