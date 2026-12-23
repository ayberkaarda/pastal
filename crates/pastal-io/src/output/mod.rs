//! Files for printers and plotters.
//!
//! Everything starts from a [`Drawing`], and a drawing can only be made from a
//! marker that passed the validator. There is no way to print an invalid one.

mod drawing;
mod hpgl;
mod paper;
mod pdf;
mod report;

pub use drawing::{Drawing, Ink, Label, Stroke};
pub use hpgl::{HpglError, Origin, PlotPage, PlotterOptions, read_hpgl, write_hpgl};
pub use paper::{Sheet, Tile, Tiles};
pub use pdf::{PdfError, PrintTexts, Raster, page_count, print_pdf, render_page};
pub use report::{Report, Row, Table, report_csv, report_pdf};
