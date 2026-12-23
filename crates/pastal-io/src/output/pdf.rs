//! Markers in their real size as PDF, and pictures of the finished file.

use std::sync::OnceLock;

use hayro::{
    PixmapSettings, RenderCache, RenderSettings, hayro_interpret::InterpreterSettings,
    hayro_syntax::Pdf, render, vello_cpu::color::palette::css::WHITE,
};
use krilla::{
    Document,
    color::luma,
    geom::{Path, PathBuilder, Point, Rect, Transform},
    metadata::Metadata,
    num::NormalizedF32,
    page::PageSettings,
    paint::{Fill, FillRule, LineCap, LineJoin, Stroke as PdfStroke},
    surface::Surface,
    text::{Font, Tag, TextDirection},
};
use skrifa::{FontRef, MetadataProvider, instance::Size};
use thiserror::Error;

use super::{Drawing, Ink, Sheet, Tile, Tiles};

/// Points per millimetre.
pub(super) const POINTS: f64 = 72.0 / 25.4;
/// Edge of the square that is measured after printing.
const SQUARE: f64 = 100.0;
/// Half the size of a registration mark.
const CROSS: f64 = 4.0;
/// Largest edge of a picture in pixels.
const MAX_PIXELS: f32 = 4_000.0;

static FONT: &[u8] = include_bytes!("../../assets/SofiaSans.ttf");

/// Why a PDF file could not be made or shown.
#[derive(Debug, Error)]
pub enum PdfError {
    /// The writer refused something.
    #[error("the PDF file could not be written: {0}")]
    Write(String),
    /// The font of the program is damaged.
    #[error("the font cannot be read")]
    Font,
    /// The finished file cannot be read.
    #[error("the PDF file cannot be read")]
    Read,
    /// The picture of a page could not be made.
    #[error("the picture could not be made: {0}")]
    Picture(String),
    /// There is no such page.
    #[error("the PDF file has no such page")]
    NoPage,
}

/// The texts on the sheets, in the language of the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintTexts {
    /// Names the marker on every sheet.
    pub title: String,
    /// Heading above the square, for example "Measure this square first".
    pub square: String,
    /// What to do if the square is not right.
    pub hint: String,
    /// "above"
    pub above: String,
    /// "right"
    pub right: String,
    /// The language as an IETF tag.
    pub language: String,
}

/// The font in one weight.
pub(super) fn font(weight: f32) -> Result<Font, PdfError> {
    static FONTS: OnceLock<[Option<Font>; 2]> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        [400.0, 700.0].map(|w| Font::new_variable(FONT.into(), 0, &[(Tag::new(b"wght"), w)]))
    });
    let font = &fonts[usize::from(weight > 550.0)];
    font.clone().ok_or(PdfError::Font)
}

pub(super) fn fill(lightness: u8) -> Option<Fill> {
    Some(Fill {
        paint: luma::Color::new(lightness).into(),
        opacity: NormalizedF32::ONE,
        rule: FillRule::NonZero,
    })
}

pub(super) fn pen(width: f64, lightness: u8) -> Option<PdfStroke> {
    Some(PdfStroke {
        paint: luma::Color::new(lightness).into(),
        width: (width * POINTS) as f32,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..PdfStroke::default()
    })
}

/// Writes a marker on sheets of paper, in its real size. The first page has a
/// square to measure; the others follow row by row.
///
/// # Errors
///
/// Fails if the file cannot be made.
pub fn print_pdf(drawing: &Drawing, sheet: Sheet, texts: &PrintTexts) -> Result<Vec<u8>, PdfError> {
    let mut document = Document::new();
    document.set_metadata(
        Metadata::new()
            .title(texts.title.clone())
            .language(texts.language.clone()),
    );
    // The square is printed like the marker, but on a sheet that is not
    // longer than necessary.
    let first = Sheet {
        width: sheet.width.min(Sheet::A3.width),
        height: sheet.height.min(Sheet::A3.height),
        ..sheet
    };
    calibration_page(&mut document, first, texts)?;
    let tiles = Tiles::new(sheet, drawing.length, drawing.width);
    for tile in tiles.iter() {
        let mut page = document.start_page_with(settings(sheet)?);
        let mut surface = page.surface();
        draw_tile(&mut surface, drawing, &tiles, &tile, texts)?;
        surface.finish();
        page.finish();
    }
    document
        .finish()
        .map_err(|e| PdfError::Write(format!("{e:?}")))
}

fn settings(sheet: Sheet) -> Result<PageSettings, PdfError> {
    let points = |mm: f64| (mm * POINTS) as f32;
    PageSettings::from_wh(points(sheet.width), points(sheet.height))
        .ok_or_else(|| PdfError::Write("the page has no size".into()))
}

/// Draws in millimetres with y pointing down, like the page.
pub(super) struct Pencil<'a, 'b> {
    pub surface: &'a mut Surface<'b>,
}

impl Pencil<'_, '_> {
    pub fn line(&mut self, points: &[(f64, f64)], closed: bool) {
        if let Some(path) = path(points, closed) {
            self.surface.draw_path(&path);
        }
    }

    pub fn text(
        &mut self,
        (x, y): (f64, f64),
        height: f64,
        weight: f32,
        text: &str,
    ) -> Result<(), PdfError> {
        self.surface.draw_text(
            Point::from_xy((x * POINTS) as f32, (y * POINTS) as f32),
            font(weight)?,
            // The size of a font is the height of its letters and more.
            (height * POINTS / CAPITAL) as f32,
            text,
            false,
            TextDirection::Auto,
        );
        Ok(())
    }
}

/// Height of a capital letter relative to the size of the font.
const CAPITAL: f64 = 0.7;

/// Width of a text in millimetres whose capital letters have this height.
pub(super) fn text_width(text: &str, height: f64, weight: f32) -> Result<f64, PdfError> {
    let font = FontRef::new(FONT).map_err(|_| PdfError::Font)?;
    let location = font.axes().location([("wght", weight)]);
    let size = Size::new((height / CAPITAL) as f32);
    let metrics = font.glyph_metrics(size, &location);
    let letters = font.charmap();
    let widths = text.chars().map(|c| {
        let glyph = letters.map(c).unwrap_or_default();
        f64::from(metrics.advance_width(glyph).unwrap_or(0.0))
    });
    Ok(widths.sum())
}

fn path(points: &[(f64, f64)], closed: bool) -> Option<Path> {
    let mut builder = PathBuilder::new();
    let mut points = points
        .iter()
        .map(|(x, y)| ((x * POINTS) as f32, (y * POINTS) as f32));
    let (x, y) = points.next()?;
    builder.move_to(x, y);
    for (x, y) in points {
        builder.line_to(x, y);
    }
    if closed {
        builder.close();
    }
    builder.finish()
}

fn calibration_page(
    document: &mut Document,
    sheet: Sheet,
    texts: &PrintTexts,
) -> Result<(), PdfError> {
    let mut page = document.start_page_with(settings(sheet)?);
    let mut surface = page.surface();
    let mut pencil = Pencil {
        surface: &mut surface,
    };
    let (left, top) = (sheet.margin + 10.0, sheet.margin + 45.0);
    pencil.surface.set_fill(fill(0));
    pencil.text((left, sheet.margin + 12.0), 6.0, 700.0, &texts.square)?;
    pencil.text((left, sheet.margin + 22.0), 3.2, 400.0, &texts.hint)?;
    pencil.text((left, sheet.margin + 30.0), 3.2, 400.0, &texts.title)?;
    pencil.text((left + 38.0, top + 53.0), 6.0, 700.0, "100 mm")?;
    pencil.surface.set_fill(None);
    pencil.surface.set_stroke(pen(0.2, 0));
    let (right, bottom) = (left + SQUARE, top + SQUARE);
    pencil.line(
        &[(left, top), (right, top), (right, bottom), (left, bottom)],
        true,
    );
    for i in 1..10 {
        let at = f64::from(i) * 10.0;
        let tick = if i == 5 { 5.0 } else { 3.0 };
        pencil.line(&[(left + at, top), (left + at, top + tick)], false);
        pencil.line(&[(left, top + at), (left + tick, top + at)], false);
    }
    surface.finish();
    page.finish();
    Ok(())
}

fn draw_tile(
    surface: &mut Surface<'_>,
    drawing: &Drawing,
    tiles: &Tiles,
    tile: &Tile,
    texts: &PrintTexts,
) -> Result<(), PdfError> {
    let margin = tiles.sheet.margin;
    let (printed_x, printed_y) = tiles.sheet.printed();
    let place = |(x, y): (f64, f64)| (margin + x - tile.min.0, margin + tile.max.1 - y);
    let points = |mm: f64| (mm * POINTS) as f32;
    let area = Rect::from_xywh(
        points(margin),
        points(margin),
        points(printed_x),
        points(printed_y),
    );
    let mut clip = PathBuilder::new();
    clip.push_rect(area.ok_or(PdfError::NoPage)?);
    let clip = clip.finish().ok_or(PdfError::NoPage)?;
    surface.push_clip_path(&clip, &FillRule::NonZero);

    for ink in [Ink::Frame, Ink::Mark, Ink::Cut] {
        surface.set_fill(None);
        surface.set_stroke(pen(ink.width(), if ink == Ink::Mark { 70 } else { 0 }));
        for stroke in drawing.strokes.iter().filter(|s| s.ink == ink) {
            let (min, max) = stroke.bounds();
            let reach = ink.width();
            let meets = min.0 <= tile.max.0 + reach
                && max.0 >= tile.min.0 - reach
                && min.1 <= tile.max.1 + reach
                && max.1 >= tile.min.1 - reach;
            if meets {
                let line: Vec<_> = stroke.points.iter().copied().map(place).collect();
                Pencil { surface }.line(&line, stroke.closed);
            }
        }
    }
    surface.set_stroke(None);
    surface.set_fill(fill(0));
    for label in &drawing.labels {
        let half = text_width(&label.text, label.height, 400.0)? / 2.0;
        let near = |v: f64, min: f64, max: f64| v + half >= min && v - half <= max;
        if near(label.at.0, tile.min.0, tile.max.0) && near(label.at.1, tile.min.1, tile.max.1) {
            let (x, y) = place(label.at);
            // Turning is clockwise here, because y points down.
            surface.push_transform(&Transform::from_translate(points(x), points(y)));
            surface.push_transform(&Transform::from_rotate(-label.degrees as f32));
            let start = (-half, label.height / 2.0);
            Pencil { surface }.text(start, label.height, 400.0, &label.text)?;
            surface.pop();
            surface.pop();
        }
    }
    surface.set_fill(None);
    surface.set_stroke(pen(0.2, 0));
    for (x, y) in tiles.registration_marks(tile) {
        let (x, y) = place((x, y));
        Pencil { surface }.line(&[(x - CROSS, y), (x + CROSS, y)], false);
        Pencil { surface }.line(&[(x, y - CROSS), (x, y + CROSS)], false);
    }
    surface.pop();
    caption(surface, tiles, tile, texts)
}

/// The name of the sheet and its neighbours, in the lower margin.
fn caption(
    surface: &mut Surface<'_>,
    tiles: &Tiles,
    tile: &Tile,
    texts: &PrintTexts,
) -> Result<(), PdfError> {
    let mut text = format!("{}   {}", tile.name(), texts.title);
    if tile.row > 0 {
        let above = tiles.tile(tile.column, tile.row - 1).name();
        text.push_str(&format!("   {}: {above}", texts.above));
    }
    if tile.column + 1 < tiles.columns {
        let right = tiles.tile(tile.column + 1, tile.row).name();
        text.push_str(&format!("   {}: {right}", texts.right));
    }
    surface.set_stroke(None);
    surface.set_fill(fill(0));
    let y = tiles.sheet.height - tiles.sheet.margin + 4.0;
    Pencil { surface }.text((tiles.sheet.margin, y), 2.6, 700.0, &text)
}

/// A picture of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raster {
    /// Pixels in a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// Four bytes per pixel: red, green, blue, opacity.
    pub pixels: Vec<u8>,
}

impl Raster {
    /// The picture as a PNG file.
    ///
    /// # Errors
    ///
    /// Fails if the number of pixels does not match the size.
    pub fn png(&self) -> Result<Vec<u8>, PdfError> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(picture)?;
        writer.write_image_data(&self.pixels).map_err(picture)?;
        writer.finish().map_err(picture)?;
        Ok(file)
    }
}

fn picture(error: png::EncodingError) -> PdfError {
    PdfError::Picture(error.to_string())
}

/// How many pages a PDF file has.
///
/// # Errors
///
/// Fails if it is not a PDF file.
pub fn page_count(file: &[u8]) -> Result<usize, PdfError> {
    let pdf = Pdf::new(file.to_vec()).map_err(|_| PdfError::Read)?;
    Ok(pdf.pages().len())
}

/// Draws a page of a finished file. `scale` is in pixels per point.
///
/// # Errors
///
/// Fails if the file cannot be read or has no such page.
pub fn render_page(file: &[u8], page: usize, scale: f32) -> Result<Raster, PdfError> {
    let pdf = Pdf::new(file.to_vec()).map_err(|_| PdfError::Read)?;
    let page = pdf.pages().get(page).ok_or(PdfError::NoPage)?;
    let (width, height) = page.render_dimensions();
    let scale = scale.min(MAX_PIXELS / width.max(height));
    let picture = render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    Ok(Raster {
        width: picture.width().into(),
        height: picture.height().into(),
        // The page is opaque, so the colours are not weakened by the opacity.
        pixels: picture.data_as_u8_slice().to_vec(),
    })
}
