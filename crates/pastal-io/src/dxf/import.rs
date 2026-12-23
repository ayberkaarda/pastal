//! Reads a whole file.

use std::collections::{BTreeMap, HashSet};

use super::{
    Answers, DxfError, FileInfo, ImportReport, MAX_BYTES, Unit, UnitChoice, UnitProblem,
    UnitQuestion, UnitSource, Warning, WarningKind,
    document::{Document, RawEntity, find, read},
    entity::{Shape, number, shape},
    piece::{Context, OUTLINE, build, key_value, layer_number, set},
    text::decode,
};

/// A pattern whose largest piece is shorter or longer than this many
/// millimetres is not a garment.
const PLAUSIBLE_MM: std::ops::RangeInclusive<f64> = 100.0..=10_000.0;

/// The result of reading a file.
#[derive(Debug, Clone, PartialEq)]
pub enum ImportOutcome {
    /// The file was read.
    Done(Box<ImportReport>),
    /// The unit is not certain. Ask the user, then import again with it.
    UnitNeeded(UnitQuestion),
}

/// Reads a pattern. `answers` holds what the user decided, for example about a
/// [`UnitQuestion`].
///
/// # Errors
///
/// Fails if the bytes are not an ASCII DXF file or are over a limit. Defects of
/// single pieces are listed in the report.
pub fn import_dxf(bytes: &[u8], answers: &Answers) -> Result<ImportOutcome, DxfError> {
    if bytes.len() > MAX_BYTES {
        return Err(DxfError::TooLarge);
    }
    let decoded = decode(bytes)?;
    let mut document = read(&decoded.text)?;
    let mut warnings = Vec::new();
    let mut warn = |line, kind| {
        warnings.push(Warning {
            block: None,
            line,
            kind,
        });
    };
    if let Some(kind) = decoded.warning {
        warn(1, kind);
    }
    if let Some(line) = document.truncated_at {
        warn(line, WarningKind::Truncated);
    }
    for section in &document.unknown_sections {
        let name = section.value.trim().to_owned();
        warn(section.line, WarningKind::UnknownSection(name));
    }
    // Names with a star belong to the drawing program, not to the pattern.
    for block in document.blocks.extract_if(.., |b| b.name.starts_with('*')) {
        document.entities.extend(block.entities);
    }

    let style = Style::read(&document, &mut warn);
    let (unit, unit_source) = match answers.unit {
        Some(unit) => (unit, UnitSource::User),
        None => match stated_unit(&document, style.unit) {
            Ok(unit) => (unit, UnitSource::File),
            Err(question) => return Ok(ImportOutcome::UnitNeeded(question)),
        },
    };

    let mut context = Context::new(unit.in_mm(), &answers.layers);
    context.sample_size = style.sample_size.as_deref();
    let mut pieces = Vec::new();
    let mut blocks = Vec::new();
    let mut rejected = Vec::new();
    let mut seen = HashSet::new();
    for block in &document.blocks {
        match build(block, &mut context, &mut warnings) {
            Ok(piece) => {
                if !seen.insert((piece.name.clone(), piece.size.clone())) {
                    warnings.push(Warning {
                        block: Some(block.name.to_owned()),
                        line: block.line,
                        kind: WarningKind::DuplicatePiece,
                    });
                }
                pieces.push(piece);
                blocks.push(block.name.to_owned());
            }
            Err(reason) => rejected.push(reason),
        }
    }
    Ok(ImportOutcome::Done(Box::new(ImportReport {
        file: FileInfo {
            style: style.name,
            sample_size: style.sample_size,
            author: style.author,
            unit,
            unit_source,
            encoding: decoded.encoding,
            notes: style.notes,
        },
        pieces,
        blocks,
        warnings,
        rejected,
    })))
}

#[derive(Default)]
struct Style {
    name: Option<String>,
    sample_size: Option<String>,
    author: Option<String>,
    unit: Option<Unit>,
    notes: Vec<String>,
}

impl Style {
    /// Reads everything that is drawn outside the pieces.
    fn read(document: &Document<'_>, warn: &mut impl FnMut(u32, WarningKind)) -> Self {
        let mut style = Self::default();
        let mut outside: BTreeMap<&str, (usize, u32)> = BTreeMap::new();
        let blocks: HashSet<&str> = document.blocks.iter().map(|b| b.name).collect();
        for entity in &document.entities {
            if entity.kind == "INSERT" {
                placement(entity, &blocks, warn);
                continue;
            }
            match shape(entity, 1.0) {
                Ok(Shape::Text { lines, .. }) => {
                    for line in lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
                        style.text(line, entity.line, warn);
                    }
                }
                _ => {
                    outside.entry(entity.layer()).or_insert((0, entity.line)).0 += 1;
                }
            }
        }
        for (layer, (count, line)) in outside {
            let layer = layer.to_owned();
            warn(line, WarningKind::OutsidePieces { layer, count });
        }
        style
    }

    fn text(&mut self, text: &str, line: u32, warn: &mut impl FnMut(u32, WarningKind)) {
        let (key, value) = key_value(text).unwrap_or_default();
        let (key, result) = match key.as_str() {
            "style name" | "style" => ("Style Name", set(&mut self.name, value)),
            "sample size" => ("Sample Size", set(&mut self.sample_size, value)),
            "author" => ("Author", set(&mut self.author, value)),
            "units" if unit_named(value).is_some() => {
                let unit = unit_named(value);
                let same = self.unit.is_none() || self.unit == unit;
                self.unit = self.unit.or(unit);
                ("Units", if same { Ok(()) } else { Err(value.to_owned()) })
            }
            "grade rule table" if value.is_empty() => return,
            "grade rule table" => {
                warn(line, WarningKind::GradingNotApplied(value.to_owned()));
                return;
            }
            _ => {
                self.notes.push(text.to_owned());
                return;
            }
        };
        if let Err(ignored) = result {
            warn(line, WarningKind::RepeatedText { key, ignored });
        }
    }
}

fn unit_named(value: &str) -> Option<Unit> {
    match value.to_ascii_uppercase().as_str() {
        "METRIC" | "MM" => Some(Unit::Millimetre),
        "CM" => Some(Unit::Centimetre),
        "ENGLISH" | "IMPERIAL" | "INCH" => Some(Unit::Inch),
        _ => None,
    }
}

/// Checks that a placed piece exists and has its original size.
fn placement(
    entity: &RawEntity<'_>,
    blocks: &HashSet<&str>,
    warn: &mut impl FnMut(u32, WarningKind),
) {
    let name = entity.value(2).unwrap_or_default();
    if !blocks.contains(name) {
        warn(entity.line, WarningKind::MissingBlock(name.to_owned()));
        return;
    }
    let scaled = [41, 42].into_iter().any(|code| {
        find(&entity.tags, code)
            .is_some_and(|tag| number(tag).map_or(true, |scale| (scale - 1.0).abs() > 1e-6))
    });
    if scaled {
        warn(entity.line, WarningKind::ScaledPlacement);
    }
}

/// The unit that the file states, if it can be true.
fn stated_unit(document: &Document<'_>, text: Option<Unit>) -> Result<Unit, UnitQuestion> {
    let header = match document.header_unit {
        Some("1") => Some(Unit::Inch),
        Some("4") => Some(Unit::Millimetre),
        Some("5") => Some(Unit::Centimetre),
        _ => None,
    };
    let Some((block, length, width)) = largest_piece(document) else {
        // Nothing in the file has a size, so there is nothing to ask.
        return Ok(text.or(header).unwrap_or(Unit::Millimetre));
    };
    let problem = match (text, header) {
        (Some(text), Some(header)) if text != header => UnitProblem::Contradiction { text, header },
        (Some(stated), _) | (None, Some(stated)) => {
            if PLAUSIBLE_MM.contains(&(length.max(width) * stated.in_mm())) {
                return Ok(stated);
            }
            UnitProblem::Implausible { stated }
        }
        (None, None) => UnitProblem::Missing,
    };
    Err(UnitQuestion {
        problem,
        block: block.to_owned(),
        choices: Unit::ALL
            .into_iter()
            .map(|unit| UnitChoice {
                unit,
                length_mm: length * unit.in_mm(),
                width_mm: width * unit.in_mm(),
            })
            .collect(),
    })
}

/// The block with the longest cut line box, and its size in file units.
fn largest_piece<'a>(document: &Document<'a>) -> Option<(&'a str, f64, f64)> {
    document
        .blocks
        .iter()
        .filter_map(|block| {
            let mut min = (f64::INFINITY, f64::INFINITY);
            let mut max = (f64::NEG_INFINITY, f64::NEG_INFINITY);
            for entity in &block.entities {
                if layer_number(entity.layer()) != Some(OUTLINE) {
                    continue;
                }
                if let Ok(Shape::Path(path) | Shape::Circle { path, .. }) = shape(entity, 1.0) {
                    for p in &path.points {
                        min = (min.0.min(p.x), min.1.min(p.y));
                        max = (max.0.max(p.x), max.1.max(p.y));
                    }
                }
            }
            (min.0 <= max.0).then_some((block.name, max.0 - min.0, max.1 - min.1))
        })
        .max_by(|a, b| a.1.max(a.2).total_cmp(&b.1.max(b.2)))
}
