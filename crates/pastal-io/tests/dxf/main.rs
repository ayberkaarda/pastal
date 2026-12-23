//! Tests of the DXF reader with synthetic files.

mod defects;
mod fixtures;
mod properties;
mod shirt;
mod whole_shirt;
mod writer;

use pastal_io::dxf::{ImportOutcome, ImportReport, Unit, import_dxf};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn import(bytes: &[u8], unit: Option<Unit>) -> Result<ImportReport, Box<dyn std::error::Error>> {
    match import_dxf(bytes, unit)? {
        ImportOutcome::Done(report) => Ok(*report),
        ImportOutcome::UnitNeeded(question) => Err(format!("{question:?}").into()),
    }
}
