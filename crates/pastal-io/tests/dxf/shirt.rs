//! A shirt in five sizes. The pattern is made up; its measurements are close
//! to a real shirt but were not taken from one.

use crate::writer::{Dxf, Pattern};

const SIZES: [&str; 5] = ["S", "M", "L", "XL", "XXL"];

pub fn shirt() -> Pattern {
    let mut pattern = Pattern::new(&[
        "Style Name: GOMLEK 01",
        "Creation Date: 01-12-2026",
        "Creation Time: 12:00",
        "Author: Synthetic pattern;Fixture writer;1",
        "Sample Size: L",
        "Grade Rule Table:",
        "Units: METRIC",
        "ASTM/D13 Proposal 1 Version: D 6673-10",
    ]);
    for (step, size) in (-2i8..).zip(SIZES) {
        let step = f64::from(step);
        let pieces = [
            ("ON BEDEN", "1,1", front(step)),
            ("ARKA BEDEN", "1", back(step)),
            ("ROBA", "2", yoke(step)),
            ("KOL", "1,1", sleeve(step)),
            ("YAKA", "2", collar(step)),
            ("YAKA AYAGI", "2", stand(step)),
            ("MANSET", "2,2", cuff(step)),
            ("CEP", "1", pocket()),
        ];
        for (name, quantity, shape) in pieces {
            let mut piece = Dxf::default();
            piece
                .text(1, &format!("Piece Name: {name}"))
                .text(1, &format!("Size: {size}"))
                .text(1, &format!("Quantity: {quantity}"))
                .text(1, "Material: ANA KUMAS");
            piece.raw(&shape.to_string());
            pattern.block(&format!("{}-{size}", name.replace(' ', "-")), &piece);
        }
    }
    pattern
}

/// The cut line together with its turn points.
fn outline(dxf: &mut Dxf, points: &[(f64, f64, f64)]) {
    dxf.polyline(1, true, points);
    for (x, y, _) in points {
        dxf.point(2, (*x, *y));
    }
}

fn front(step: f64) -> Dxf {
    let (length, width) = (740.0 + 10.0 * step, 280.0 + 12.0 * step);
    let mut dxf = Dxf::default();
    outline(
        &mut dxf,
        &[
            (0.0, 0.0, 0.0),
            (0.0, width, 0.0),
            (length - 230.0, width, 0.2),
            (length - 10.0, width - 55.0, 0.0),
            (length + 25.0, 85.0, 0.35),
            (length - 70.0, 0.0, 0.0),
        ],
    );
    dxf.line(7, (150.0, 140.0), (550.0, 140.0))
        .notch((200.0, width), 6.0, 270.0)
        // The corners of the pocket.
        .point(13, (length - 260.0, 80.0))
        .point(13, (length - 260.0, 200.0))
        .line(8, (0.0, 30.0), (length - 70.0, 30.0))
        .point(9, (length - 260.0, 80.0));
    dxf
}

fn back(step: f64) -> Dxf {
    let (length, width) = (690.0 + 10.0 * step, 560.0 + 24.0 * step);
    let points = [
        (0.0, 0.0, 0.0),
        (0.0, width, 0.0),
        (length - 200.0, width, 0.2),
        (length, width - 45.0, 0.0),
        (length, 45.0, 0.2),
        (length - 200.0, 0.0, 0.0),
    ];
    let mut dxf = Dxf::default();
    outline(&mut dxf, &points);
    dxf.polyline(84, true, &points)
        .line(7, (150.0, width / 2.0), (550.0, width / 2.0))
        .notch((200.0, width), 6.0, 270.0)
        .notch((200.0, 0.0), 6.0, 90.0);
    dxf
}

/// Drawn across the page, so its grain line is vertical.
fn yoke(step: f64) -> Dxf {
    let length = 470.0 + 24.0 * step;
    let middle = length / 2.0;
    let mut dxf = Dxf::default();
    outline(
        &mut dxf,
        &[
            (0.0, 0.0, 0.0),
            (110.0, 0.0, 0.0),
            (135.0, middle - 80.0, -0.35),
            (135.0, middle + 80.0, 0.0),
            (110.0, length, 0.0),
            (0.0, length, 0.0),
        ],
    );
    dxf.line(7, (60.0, 100.0), (60.0, 300.0));
    dxf
}

/// The cap is a spline, so the cut line comes in two parts.
fn sleeve(step: f64) -> Dxf {
    let (length, half) = (600.0 + 8.0 * step, 195.0 + 8.0 * step);
    let side = length - 130.0;
    let mut dxf = Dxf::default();
    dxf.polyline(
        1,
        false,
        &[
            (side, 0.0, 0.0),
            (0.0, half - 125.0, 0.0),
            (0.0, half + 125.0, 0.0),
            (side, 2.0 * half, 0.0),
        ],
    )
    .spline(
        1,
        &[
            (side, 2.0 * half),
            (side + 30.0, 1.65 * half),
            (length + 20.0, 1.4 * half),
            (length + 20.0, 0.6 * half),
            (side + 30.0, 0.35 * half),
            (side, 0.0),
        ],
    )
    .line(7, (100.0, half), (450.0, half))
    .notch((0.0, half), 6.0, 0.0);
    dxf
}

fn collar(step: f64) -> Dxf {
    let length = 420.0 + 10.0 * step;
    let mut dxf = Dxf::default();
    outline(
        &mut dxf,
        &[
            (12.0, 0.0, 0.0),
            (0.0, 72.0, 0.0),
            (length, 72.0, 0.0),
            (length - 12.0, 0.0, 0.0),
        ],
    );
    dxf.line(7, (100.0, 35.0), (300.0, 35.0));
    dxf
}

fn stand(step: f64) -> Dxf {
    let length = 460.0 + 10.0 * step;
    let mut dxf = Dxf::default();
    outline(
        &mut dxf,
        &[
            (0.0, 0.0, -0.2),
            (30.0, 40.0, 0.0),
            (length - 30.0, 40.0, -0.2),
            (length, 0.0, 0.0),
        ],
    );
    dxf.line(7, (100.0, 20.0), (300.0, 20.0));
    dxf
}

/// Four loose lines.
fn cuff(step: f64) -> Dxf {
    let length = 250.0 + 6.0 * step;
    let corners = [(0.0, 0.0), (length, 0.0), (length, 72.0), (0.0, 72.0)];
    let mut dxf = Dxf::default();
    for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        dxf.line(1, *a, *b);
    }
    dxf.line(7, (50.0, 36.0), (200.0, 36.0));
    dxf
}

fn pocket() -> Dxf {
    let mut dxf = Dxf::default();
    outline(
        &mut dxf,
        &[
            (0.0, 60.0, 0.0),
            (20.0, 0.0, 0.0),
            (140.0, 0.0, 0.0),
            (140.0, 120.0, 0.0),
            (20.0, 120.0, 0.0),
        ],
    );
    dxf.line(7, (30.0, 60.0), (120.0, 60.0))
        .point(9, (140.0, 0.0));
    dxf
}
