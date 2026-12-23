#![no_main]
//! Reads arbitrary bytes as a pattern file. Every usable piece has to keep the
//! promises that the rest of the program relies on.

use libfuzzer_sys::fuzz_target;
use pastal_io::dxf::{Answers, ImportOutcome, Unit, UnknownLines, import_dxf};

fuzz_target!(|bytes: &[u8]| {
    let answers = Answers {
        unit: Some(Unit::Millimetre),
        layers: [
            ("0".to_owned(), UnknownLines::Cutouts),
            ("42".to_owned(), UnknownLines::Marks),
        ]
        .into(),
    };
    let report = match import_dxf(bytes, &Answers::default()) {
        Ok(ImportOutcome::Done(report)) => report,
        Ok(ImportOutcome::UnitNeeded(_)) => match import_dxf(bytes, &answers) {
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
