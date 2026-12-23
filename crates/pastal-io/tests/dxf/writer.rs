//! Writes the synthetic pattern files.

use std::fmt::{Display, Write};

/// DXF text under construction.
#[derive(Default, Clone)]
pub struct Dxf(String);

impl Dxf {
    pub fn tag(&mut self, code: i32, value: impl Display) -> &mut Self {
        // Writing to a string cannot fail.
        let _ = writeln!(self.0, "{code:>3}\n{value}");
        self
    }

    fn at(&mut self, (x, y): (f64, f64)) -> &mut Self {
        self.tag(10, format_args!("{x:.4}"))
            .tag(20, format_args!("{y:.4}"))
    }

    fn entity(&mut self, kind: &str, layer: impl Display) -> &mut Self {
        self.tag(0, kind).tag(8, layer)
    }

    pub fn text(&mut self, layer: impl Display, value: &str) -> &mut Self {
        self.text_at(layer, (0.0, 0.0), value)
    }

    pub fn text_at(&mut self, layer: impl Display, at: (f64, f64), value: &str) -> &mut Self {
        self.entity("TEXT", layer).at(at).tag(40, 5).tag(1, value)
    }

    pub fn line(&mut self, layer: impl Display, a: (f64, f64), b: (f64, f64)) -> &mut Self {
        self.entity("LINE", layer)
            .at(a)
            .tag(11, format_args!("{:.4}", b.0))
            .tag(21, format_args!("{:.4}", b.1))
    }

    /// A polyline of `(x, y, bulge)`.
    pub fn polyline(
        &mut self,
        layer: impl Display + Copy,
        closed: bool,
        points: &[(f64, f64, f64)],
    ) -> &mut Self {
        self.entity("POLYLINE", layer)
            .tag(66, 1)
            .tag(70, u8::from(closed));
        for (x, y, bulge) in points {
            self.entity("VERTEX", layer).at((*x, *y));
            if *bulge != 0.0 {
                self.tag(42, bulge);
            }
        }
        self.entity("SEQEND", layer)
    }

    pub fn rectangle(&mut self, layer: impl Display + Copy, length: f64, width: f64) -> &mut Self {
        self.polyline(
            layer,
            true,
            &[
                (0.0, 0.0, 0.0),
                (length, 0.0, 0.0),
                (length, width, 0.0),
                (0.0, width, 0.0),
            ],
        )
    }

    /// A clamped cubic spline with evenly spaced knots.
    pub fn spline(&mut self, layer: impl Display, control: &[(f64, f64)]) -> &mut Self {
        self.entity("SPLINE", layer).tag(70, 8).tag(71, 3);
        let last = control.len() - 3;
        for i in 0..control.len() + 4 {
            self.tag(40, i.saturating_sub(3).min(last));
        }
        for p in control {
            self.at(*p);
        }
        self
    }

    pub fn point(&mut self, layer: impl Display, at: (f64, f64)) -> &mut Self {
        self.entity("POINT", layer).at(at)
    }

    pub fn notch(&mut self, at: (f64, f64), depth: f64, angle: f64) -> &mut Self {
        self.point(4, at).tag(30, depth).tag(50, angle)
    }

    pub fn insert(&mut self, name: &str, scale: f64) -> &mut Self {
        self.entity("INSERT", 1).tag(2, name).at((0.0, 0.0));
        if scale != 1.0 {
            self.tag(41, scale).tag(42, scale);
        }
        self
    }

    pub fn raw(&mut self, text: &str) -> &mut Self {
        self.0.push_str(text);
        self
    }
}

impl Display for Dxf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A pattern file with named blocks.
#[derive(Clone)]
pub struct Pattern {
    pub header: Dxf,
    pub blocks: Vec<(String, Dxf)>,
    /// Elements outside the pieces, without the placements.
    pub outside: Dxf,
    pub style: Vec<String>,
}

impl Pattern {
    pub fn new(style: &[&str]) -> Self {
        Self {
            header: Dxf::default(),
            blocks: Vec::new(),
            outside: Dxf::default(),
            style: style.iter().map(|&s| s.to_owned()).collect(),
        }
    }

    pub fn block(&mut self, name: &str, content: &Dxf) -> &mut Self {
        self.blocks.push((name.to_owned(), content.clone()));
        self
    }

    pub fn write(&self) -> String {
        let mut dxf = Dxf::default();
        dxf.tag(0, "SECTION").tag(2, "HEADER");
        dxf.raw(&self.header.0).tag(0, "ENDSEC");
        dxf.tag(0, "SECTION").tag(2, "BLOCKS");
        for (name, content) in &self.blocks {
            dxf.entity("BLOCK", 1).tag(2, name).tag(70, 0);
            dxf.at((0.0, 0.0)).raw(&content.0).entity("ENDBLK", 1);
        }
        dxf.tag(0, "ENDSEC").tag(0, "SECTION").tag(2, "ENTITIES");
        for line in &self.style {
            dxf.text(1, line);
        }
        for (name, _) in &self.blocks {
            dxf.insert(name, 1.0);
        }
        dxf.raw(&self.outside.0).tag(0, "ENDSEC").tag(0, "EOF");
        dxf.0
    }
}
