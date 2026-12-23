//! Files for printers and plotters, and the cloth report.

use std::collections::BTreeMap;

use pastal_geom::{Um, validator::ValidMarker};
use pastal_io::output::{
    Drawing, Origin, PlotterOptions, PrintTexts, Raster, Report, Row, Sheet, Table, Tiles,
    print_pdf, read_hpgl, render_page, report_csv, report_pdf, write_hpgl,
};

use crate::{
    ProjectError, Session,
    view::{
        ColourReport, OriginName, OtherPlan, OutputFormat, OutputView, PaperName, PieceReport,
        PlotLabel, PlotView, ReportFormat, ReportTable, ReportText, ReportView, SheetTexts,
        SheetsView, length, number, whole,
    },
};

/// Pixels per point of a picture, at most.
const MAX_SCALE: f32 = 4.0;

/// A finished file. What the user sees is read from it, and it is saved as it
/// is.
#[derive(Debug, Clone)]
pub struct Printed {
    marker: ValidMarker,
    content: Vec<u8>,
    view: OutputView,
}

impl Printed {
    /// Makes the file.
    ///
    /// # Errors
    ///
    /// Fails if a setting is out of range.
    pub fn new(
        number: u32,
        marker: ValidMarker,
        drawing: &Drawing,
        format: OutputFormat,
        texts: SheetTexts,
    ) -> Result<Self, ProjectError> {
        let (content, sheets, plot) = match format {
            OutputFormat::Pdf { paper } => {
                let sheet = match paper {
                    PaperName::A4 => Sheet::A4,
                    PaperName::A3 => Sheet::A3,
                    PaperName::Roll => Sheet::roll(drawing.length, drawing.width),
                };
                let tiles = Tiles::new(sheet, drawing.length, drawing.width);
                let content = print_pdf(drawing, sheet, &texts.into())?;
                let sheets = SheetsView {
                    columns: tiles.columns,
                    rows: tiles.rows,
                    paper_width: sheet.width,
                    paper_height: sheet.height,
                    margin: sheet.margin,
                    overlap: sheet.overlap,
                };
                (content, Some(sheets), None)
            }
            OutputFormat::Plotter {
                pen,
                speed,
                origin,
                frame,
            } => {
                let byte = |value: u32| u8::try_from(value).unwrap_or(u8::MAX);
                let speed = speed.map(|s| whole("speed", s, 1, 100)).transpose()?;
                let frame = frame.map(|f| length("frame", f, 200.0, 100_000.0));
                let options = PlotterOptions {
                    pen: byte(whole("pen", pen, 1, 8)?),
                    speed: speed.map(byte),
                    origin: match origin {
                        OriginName::Corner => Origin::Corner,
                        OriginName::Middle => Origin::Middle,
                    },
                    frame: frame.transpose()?.map(Um::to_mm),
                };
                let file = write_hpgl(drawing, &options);
                let plot = plot_views(&file)?;
                (file.into_bytes(), None, Some(plot))
            }
        };
        let view = OutputView {
            marker: number,
            length: drawing.length,
            width: drawing.width,
            bytes: crate::view::number(content.len()),
            sheets,
            plot,
        };
        Ok(Self {
            marker,
            content,
            view,
        })
    }

    /// What the user sees of it.
    #[must_use]
    pub fn view(&self) -> &OutputView {
        &self.view
    }

    /// The file.
    #[must_use]
    pub fn content(&self) -> &[u8] {
        &self.content
    }

    /// The ending of its name.
    #[must_use]
    pub fn extension(&self) -> &'static str {
        if self.view.plot.is_some() {
            "plt"
        } else {
            "pdf"
        }
    }

    /// Draws a page of a PDF file. `scale` is in pixels per point.
    ///
    /// # Errors
    ///
    /// Fails if there is no such page.
    pub fn page(&self, page: u32, scale: f32) -> Result<Raster, ProjectError> {
        if self.view.sheets.is_none() || !(0.01..=MAX_SCALE).contains(&scale) {
            return Err(ProjectError::Unknown);
        }
        let page = usize::try_from(page).map_err(|_| ProjectError::Unknown)?;
        Ok(render_page(&self.content, page, scale)?)
    }
}

/// Makes the file of a report. The interface wrote the texts, so that the file
/// says exactly what is on the screen.
///
/// # Errors
///
/// Fails if the PDF file cannot be made.
pub fn report_file(report: ReportText, format: ReportFormat) -> Result<Vec<u8>, ProjectError> {
    let language = report.language;
    let table = |table: ReportTable| Table {
        title: table.title,
        head: table.head,
        rows: table
            .rows
            .into_iter()
            .map(|row| Row {
                cells: row.cells,
                total: row.total,
            })
            .collect(),
    };
    let report = Report {
        title: report.title,
        facts: report.facts,
        tables: report.tables.into_iter().map(table).collect(),
    };
    Ok(match format {
        ReportFormat::Pdf => report_pdf(&report, &language)?,
        ReportFormat::Csv => {
            // Languages that write 0,5 separate the cells by semicolons.
            let separator = if language.starts_with("en") { ',' } else { ';' };
            report_csv(&report, separator).into_bytes()
        }
    })
}

impl From<SheetTexts> for PrintTexts {
    fn from(texts: SheetTexts) -> Self {
        Self {
            title: texts.title,
            square: texts.square,
            hint: texts.hint,
            above: texts.above,
            right: texts.right,
            language: texts.language,
        }
    }
}

fn plot_views(file: &str) -> Result<Vec<PlotView>, ProjectError> {
    let pages = read_hpgl(file)?.into_iter().map(|page| PlotView {
        lines: page
            .strokes
            .into_iter()
            .map(|line| line.into_iter().map(|(x, y)| [x, y]).collect())
            .collect(),
        labels: page
            .labels
            .into_iter()
            .map(|label| PlotLabel {
                at: [label.at.0, label.at.1],
                degrees: label.degrees,
                height: label.height,
                text: label.text,
            })
            .collect(),
    });
    Ok(pages.collect())
}

impl Session {
    /// A valid marker and its drawing. Making a file from it takes longer and
    /// does not need the session.
    ///
    /// # Errors
    ///
    /// Fails if the plan is out of date or if the marker breaks a rule.
    pub fn drawing(&mut self, marker: u32) -> Result<(ValidMarker, Drawing), ProjectError> {
        let (spec, valid) = self.valid_marker(marker)?;
        let drawing = Drawing::new(&spec, &valid, &self.enlarged()?);
        Ok((valid, drawing))
    }

    /// Checks that a finished file still shows the marker as it is now.
    ///
    /// # Errors
    ///
    /// Fails if the marker was changed or is not valid any more.
    pub fn check_printed(&mut self, printed: &Printed) -> Result<(), ProjectError> {
        let (_, valid) = self.valid_marker(printed.view.marker)?;
        if valid.marker() == printed.marker.marker() {
            Ok(())
        } else {
            Err(ProjectError::Changed)
        }
    }

    /// Remembers that a finished file was saved.
    ///
    /// # Errors
    ///
    /// Fails if the marker does not exist any more.
    pub fn accept_printed(&mut self, printed: &Printed) -> Result<(), ProjectError> {
        self.check_printed(printed)?;
        self.mark_exported(printed.view.marker)
    }

    /// The cloth report of the chosen plan.
    ///
    /// # Errors
    ///
    /// Fails if there is no plan, if it is out of date, or if one of its
    /// markers breaks a rule. The numbers would be wrong then.
    pub fn report(&mut self) -> Result<ReportView, ProjectError> {
        let plan = self.chosen_plan().ok_or(ProjectError::Outdated)?.clone();
        let patterns = self.enlarged()?;
        let width = self.project().fabric.usable_width().to_mm();
        let mut counts: BTreeMap<_, u32> = BTreeMap::new();
        let mut colours: BTreeMap<&str, (u32, f64)> = BTreeMap::new();
        let end_loss = self.project().room.end_loss;
        for lay in &plan.lays {
            let marker = self.marker_for(&lay.ratio).ok_or(ProjectError::Unknown)?;
            let (_, valid) = self.valid_marker(number(marker))?;
            let layout = valid.marker();
            let plies: u32 = lay.plies.values().sum();
            for placement in &layout.placements {
                *counts.entry(placement.piece).or_default() += plies;
            }
            for (colour, plies) in &lay.plies {
                let entry = colours.entry(colour).or_default();
                entry.0 += plies;
                entry.1 += (layout.length + end_loss).to_mm() * f64::from(*plies);
            }
        }
        let view = self.plan_view(&plan, false)?;
        let garments = |lines: &[pastal_model::OrderLine], colour: Option<&str>| -> u32 {
            let lines = lines.iter();
            let lines = lines.filter(|l| colour.is_none_or(|c| c == l.colour));
            lines.map(|l| l.quantity).sum()
        };
        let order = &self.project().order;
        let (ordered, cut) = (garments(order, None), garments(&plan.garments, None));
        let colours = colours
            .into_iter()
            .map(|(colour, (plies, cloth))| ColourReport {
                colour: colour.to_owned(),
                ordered: garments(order, Some(colour)),
                cut: garments(&plan.garments, Some(colour)),
                plies,
                cloth,
            });
        let colours = colours.collect();
        let pieces: Vec<_> = counts
            .into_iter()
            .filter_map(|(id, count)| {
                let pattern = patterns.get(&id)?;
                Some(PieceReport {
                    piece: id.0,
                    name: pattern.name.clone(),
                    size: pattern.size.clone(),
                    count,
                    area: pattern.outline.area_mm2(),
                })
            })
            .collect();
        let pieces_area: f64 = pieces.iter().map(|p| p.area * f64::from(p.count)).sum();
        let ends_area = view.end_loss * width;
        let all = view.cloth * width;
        Ok(ReportView {
            cloth: view.cloth,
            end_loss: view.end_loss,
            width,
            plies: view.plies,
            ordered,
            cut,
            per_garment: view.cloth / f64::from(cut.max(1)),
            colours,
            pieces_area,
            gaps_area: all - pieces_area - ends_area,
            ends_area,
            waste: (1.0 - pieces_area / all.max(f64::MIN_POSITIVE)) * 100.0,
            piece_count: pieces.iter().map(|p| p.count).sum(),
            pieces,
            others: self.other_plans(view.cloth)?,
            lays: view.lays,
        })
    }

    fn other_plans(&mut self, cloth: f64) -> Result<Vec<OtherPlan>, ProjectError> {
        let Some(set) = self.project().plans.clone() else {
            return Ok(Vec::new());
        };
        let mut others = Vec::new();
        for (index, plan) in set.planned.plans.iter().enumerate() {
            if index != set.chosen {
                others.push(OtherPlan {
                    plan: number(index),
                    lays: number(plan.lays.len()),
                    difference: self.plan_view(plan, false)?.cloth - cloth,
                });
            }
        }
        Ok(others)
    }
}
