//! Draws a marker as SVG, one unit per millimetre.

use std::fmt::Write;

use pastal_geom::{
    Outline,
    validator::{MarkerSpec, ValidMarker},
};

/// Fill colours by piece, repeated when there are more pieces.
const FILLS: [&str; 6] = [
    "#C3D6F8", "#BFE3DB", "#EDC9E8", "#F6D7AC", "#CDD6DF", "#E2E6B5",
];

/// Draws the original outlines. The marker starts at the left side.
#[must_use]
pub fn draw(spec: &MarkerSpec, marker: &ValidMarker) -> String {
    let (length, width) = (
        marker.marker().length.to_mm(),
        spec.fabric().usable_width.to_mm(),
    );
    let mut svg = String::new();
    // Writing to a string cannot fail.
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {length} {width}\">\
         <g transform=\"matrix(1 0 0 -1 0 {width})\" stroke=\"#15233B\" stroke-width=\"{}\">\
         <rect width=\"{length}\" height=\"{width}\" fill=\"#FCFDFD\"/>",
        width / 1_000.0
    );
    for flaw in &spec.fabric().flaws {
        path(&mut svg, &flaw.outline, "#B5121B");
    }
    for placement in &marker.marker().placements {
        let placed = spec
            .pieces()
            .get(&placement.piece)
            .and_then(|piece| placement.pose.apply_to(&piece.outline).ok());
        if let Some(outline) = placed {
            let fill = FILLS
                .iter()
                .cycle()
                .nth(placement.piece.0 as usize % FILLS.len());
            path(&mut svg, &outline, fill.copied().unwrap_or("none"));
        }
    }
    svg.push_str("</g></svg>\n");
    svg
}

fn path(svg: &mut String, outline: &Outline, fill: &str) {
    let _ = write!(svg, "<path fill=\"{fill}\" d=\"");
    for (i, p) in outline.points().iter().enumerate() {
        let command = if i == 0 { 'M' } else { 'L' };
        let _ = write!(svg, "{command}{} {}", p.x.to_mm(), p.y.to_mm());
    }
    svg.push_str("Z\"/>\n");
}
