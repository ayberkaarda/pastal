#![no_main]
//! Reads arbitrary bytes as a pattern file. Every usable piece has to keep the
//! promises that the rest of the program relies on.

use libfuzzer_sys::fuzz_target;
use pastal_io::dxf::{ImportOutcome, Unit, import_dxf};

fuzz_target!(|bytes: &[u8]| {
    let report = match import_dxf(bytes, None) {
        Ok(ImportOutcome::Done(report)) => report,
        Ok(ImportOutcome::UnitNeeded(_)) => match import_dxf(bytes, Some(Unit::Millimetre)) {
            Ok(ImportOutcome::Done(report)) => report,
            other => panic!("the answer to the unit question was not used: {other:?}"),
        },
        Err(_) => return,
    };
    for piece in &report.pieces {
        assert!(piece.outline.doubled_area() > 0);
        assert!(piece.quantity.as_drawn + piece.quantity.mirrored > 0);
    }
});
