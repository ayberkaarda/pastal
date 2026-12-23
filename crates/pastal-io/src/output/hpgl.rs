//! Plotter files in HP-GL/2, and a reader for the preview.
//!
//! The preview shows what is in the file, not what the program meant to write.

use std::fmt::Write;

use thiserror::Error;

use super::{Drawing, Ink, Label, Stroke};

/// Plotter units per millimetre.
const UNITS: f64 = 40.0;
/// Ends a text.
const END_OF_TEXT: char = '\u{3}';
/// Width of a letter relative to its height.
const LETTER: f64 = 0.6;
/// Most lines that the reader accepts.
const MAX_STROKES: usize = 2_000_000;

/// Where the plotter has its zero point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// In the corner. Used by most roll plotters.
    Corner,
    /// In the middle of the plot.
    Middle,
}

/// Settings of a plotter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotterOptions {
    /// The pen, from 1 to 8.
    pub pen: u8,
    /// Pen speed in centimetres per second, or the speed of the plotter.
    pub speed: Option<u8>,
    /// The zero point.
    pub origin: Origin,
    /// Longest piece of paper that is plotted before the paper moves on, in
    /// millimetres. `None` plots everything in one go.
    pub frame: Option<f64>,
}

impl Default for PlotterOptions {
    fn default() -> Self {
        Self {
            pen: 1,
            speed: None,
            origin: Origin::Corner,
            frame: None,
        }
    }
}

/// One frame of a plotter file, in millimetres.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlotPage {
    /// Its lines. The file does not know what they mean.
    pub strokes: Vec<Vec<(f64, f64)>>,
    /// Its texts.
    pub labels: Vec<Label>,
    /// The speed that was set.
    pub speed: Option<u32>,
    /// The pen that drew it.
    pub pen: u32,
}

/// Why a plotter file cannot be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum HpglError {
    /// An instruction is not used by this program.
    #[error("the instruction at byte {at} is not known")]
    Unknown {
        /// Position in the file.
        at: usize,
    },
    /// An instruction has wrong values.
    #[error("the values at byte {at} are not usable")]
    BadValue {
        /// Position in the file.
        at: usize,
    },
    /// The file has too many lines.
    #[error("the plotter file is too large")]
    TooLarge,
}

/// Writes a drawing for a plotter. The file is plain ASCII.
#[must_use]
pub fn write_hpgl(drawing: &Drawing, options: &PlotterOptions) -> String {
    let frame = options.frame.filter(|f| *f > 0.0).unwrap_or(f64::INFINITY);
    let frames = (drawing.length / frame).ceil().max(1.0) as u32;
    let extent = drawing.length.min(frame);
    let unit = |mm: f64| (mm * UNITS).round() as i64;
    let mut file = format!(
        "IN;PS{},{};SP{};",
        unit(extent),
        unit(drawing.width),
        options.pen
    );
    // Writing to a string cannot fail.
    if let Some(speed) = options.speed {
        let _ = write!(file, "VS{speed};");
    }
    file.push_str("PA;");
    let middle = match options.origin {
        Origin::Corner => (0.0, 0.0),
        Origin::Middle => (extent / 2.0, drawing.width / 2.0),
    };
    for index in 0..frames {
        let start = if frames == 1 {
            0.0
        } else {
            f64::from(index) * frame
        };
        let end = if frames == 1 {
            drawing.length
        } else {
            start + frame
        };
        let place = |(x, y): (f64, f64)| (unit(x - start - middle.0), unit(y - middle.1));
        for stroke in &drawing.strokes {
            for part in clip(stroke, start, end) {
                draw(&mut file, part.into_iter().map(place));
            }
        }
        for label in &drawing.labels {
            // A text at a border belongs to the frame of its middle.
            if (start..end).contains(&label.at.0) || (frames == 1) {
                write_label(&mut file, label, place(label.at));
            }
        }
        if index + 1 < frames {
            file.push_str("PU;FR;");
        }
    }
    file.push_str("PU;SP0;PG;");
    file
}

fn draw(file: &mut String, mut points: impl Iterator<Item = (i64, i64)>) {
    let Some((x, y)) = points.next() else { return };
    let _ = write!(file, "PU{x},{y};PD");
    let mut last = (x, y);
    let mut first = true;
    for (x, y) in points {
        if (x, y) == last && !first {
            continue;
        }
        let comma = if first { "" } else { "," };
        let _ = write!(file, "{comma}{x},{y}");
        first = false;
        last = (x, y);
    }
    file.push(';');
}

fn write_label(file: &mut String, label: &Label, (x, y): (i64, i64)) {
    let (sin, cos) = label.degrees.to_radians().sin_cos();
    let height = label.height / 10.0;
    let _ = write!(
        file,
        "PU{x},{y};LO5;DI{cos:.4},{sin:.4};SI{:.3},{height:.3};LB{}{END_OF_TEXT}",
        height * LETTER,
        plain(&label.text),
    );
}

/// The built-in letters of plotters are ASCII, so other letters are replaced
/// by the closest one.
fn plain(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            ' '..='~' => c,
            'ç' => 'c',
            'Ç' => 'C',
            'ğ' => 'g',
            'Ğ' => 'G',
            'ı' | 'î' => 'i',
            'İ' | 'Î' => 'I',
            'ö' => 'o',
            'Ö' => 'O',
            'ş' => 's',
            'Ş' => 'S',
            'ü' | 'û' => 'u',
            'Ü' | 'Û' => 'U',
            'â' => 'a',
            'Â' => 'A',
            _ => '?',
        })
        .collect()
}

/// The parts of a line between two values of x.
fn clip(stroke: &Stroke, start: f64, end: f64) -> Vec<Vec<(f64, f64)>> {
    let ((min, _), (max, _)) = stroke.bounds();
    if min >= start && max <= end {
        return vec![stroke.path().collect()];
    }
    let mut parts: Vec<Vec<(f64, f64)>> = Vec::new();
    let points: Vec<_> = stroke.path().collect();
    let mut open = false;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let Some((from, to)) = clip_segment(a, b, start, end) else {
            open = false;
            continue;
        };
        match parts.last_mut() {
            Some(part) if open && part.last() == Some(&from) => part.push(to),
            _ => parts.push(vec![from, to]),
        }
        open = to == b;
    }
    parts
}

type Segment = ((f64, f64), (f64, f64));

fn clip_segment(a: (f64, f64), b: (f64, f64), start: f64, end: f64) -> Option<Segment> {
    let (low, high) = (a.0.min(b.0), a.0.max(b.0));
    if high < start || low > end {
        return None;
    }
    let at = |x: f64| (x, a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0));
    let limit = |p: (f64, f64)| {
        if p.0 < start {
            at(start)
        } else if p.0 > end {
            at(end)
        } else {
            p
        }
    };
    Some((limit(a), limit(b)))
}

/// Reads the instructions that [`write_hpgl`] uses.
///
/// # Errors
///
/// Fails at the first instruction that is not understood.
pub fn read_hpgl(file: &str) -> Result<Vec<PlotPage>, HpglError> {
    let bytes = file.as_bytes();
    let mut pages = vec![PlotPage::default()];
    let mut state = Pen::default();
    let mut count = 0usize;
    let mut at = 0;
    while at < bytes.len() {
        let start = at;
        let code = file.get(at..at + 2).ok_or(HpglError::Unknown { at })?;
        at += 2;
        let page = pages.last_mut().ok_or(HpglError::TooLarge)?;
        if code == "LB" {
            let rest = &file[at..];
            let length = rest.find(END_OF_TEXT).ok_or(HpglError::BadValue { at })?;
            page.labels.push(Label {
                at: state.at,
                degrees: state.degrees,
                height: state.height,
                text: rest[..length].to_owned(),
            });
            at += length + 1;
            continue;
        }
        let rest = &file[at..];
        let length = rest.find(';').ok_or(HpglError::BadValue { at })?;
        let values = numbers(&rest[..length]).ok_or(HpglError::BadValue { at })?;
        at += length + 1;
        let bad = HpglError::BadValue { at: start };
        match (code, values.as_slice()) {
            ("IN" | "PA" | "PG", []) | ("PS", [_, _]) | ("LO", [_]) => {}
            ("SP", [pen]) => {
                if *pen > 0.0 {
                    page.pen = *pen as u32;
                }
            }
            ("VS", [speed]) => page.speed = Some(*speed as u32),
            ("FR", []) => {
                let next = PlotPage {
                    pen: page.pen,
                    speed: page.speed,
                    ..PlotPage::default()
                };
                pages.push(next);
            }
            ("DI", [run, rise]) => state.degrees = rise.atan2(*run).to_degrees(),
            ("SI", [_, height]) => state.height = height * 10.0,
            ("PU", points) => {
                if points.len() % 2 != 0 {
                    return Err(bad);
                }
                if let [.., x, y] = points {
                    state.at = (x / UNITS, y / UNITS);
                }
            }
            ("PD", points) => {
                if points.len() % 2 != 0 {
                    return Err(bad);
                }
                count += 1 + points.len() / 2;
                if count > MAX_STROKES {
                    return Err(HpglError::TooLarge);
                }
                let mut line = vec![state.at];
                line.extend(points.chunks(2).map(|p| (p[0] / UNITS, p[1] / UNITS)));
                state.at = line[line.len() - 1];
                page.strokes.push(line);
            }
            _ => return Err(HpglError::Unknown { at: start }),
        }
    }
    Ok(pages)
}

#[derive(Default)]
struct Pen {
    at: (f64, f64),
    degrees: f64,
    height: f64,
}

fn numbers(text: &str) -> Option<Vec<f64>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    let number = |part: &str| part.parse::<f64>().ok().filter(|n| n.is_finite());
    text.split(',').map(number).collect()
}

impl Ink {
    /// Width of the line on paper in millimetres.
    pub(super) fn width(self) -> f64 {
        match self {
            Self::Cut => 0.35,
            Self::Mark => 0.2,
            Self::Frame => 0.25,
        }
    }
}
