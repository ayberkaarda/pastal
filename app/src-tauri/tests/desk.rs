//! The commands without a window.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, channel},
    time::Duration,
};

use pastal_app::{
    desk::{Desk, ImportResult},
    events::Event,
};
use pastal_model::Unit;
use pastal_project::{
    Edit,
    view::{OutputFormat, PaperName, Quantities, ReportFormat, ReportText, SheetTexts},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn desk(name: &str) -> (Desk, Receiver<Event>, PathBuf) {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    let (sender, receiver) = channel();
    let desk = Desk::new(&folder, move |event| {
        let _ = sender.send(event);
    });
    (desk, receiver, folder)
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/dxf")
        .join(name)
}

fn code<T>(result: Result<T, pastal_app::error::CommandError>) -> Option<String> {
    result.err().map(|error| error.code)
}

#[test]
fn planning_searching_and_saving_report_as_events() -> TestResult {
    let (desk, events, folder) = desk("events");
    assert_eq!(code(desk.start_planning()), Some("no_order".into()));
    assert!(matches!(
        desk.import(&fixture("shirt-five-sizes.dxf"))
            .map_err(|e| e.code)?,
        ImportResult::Order { .. }
    ));
    // A failed start must not block the next one.
    desk.change(|s| {
        s.set_order(&[Quantities {
            size: "M".into(),
            colour: "Beyaz".into(),
            quantity: 30,
        }])
    })
    .map_err(|e| e.code)?;
    desk.start_planning().map_err(|e| e.code)?;
    assert_eq!(code(desk.start_planning()), Some("job_running".into()));
    let mut tried = 0;
    let order = loop {
        match events.recv_timeout(Duration::from_secs(90))? {
            Event::PlanProgress(progress) => tried = progress.tried,
            Event::PlanFinished(finished) => break finished.order.ok_or("planning failed")?,
            _ => {}
        }
    };
    assert!(tried > 0 && order.plans.is_some());

    desk.start_nesting(0, 1).map_err(|e| e.code)?;
    let mut reports = 0;
    let marker = loop {
        match events.recv_timeout(Duration::from_secs(30))? {
            Event::SearchProgress(_) => reports += 1,
            Event::SearchFinished(finished) => break finished.marker.ok_or("no marker")?,
            _ => {}
        }
    };
    assert!(reports >= 3 && marker.violations.is_empty());

    // Stopping keeps a marker.
    desk.start_nesting(0, 60).map_err(|e| e.code)?;
    desk.cancel();
    loop {
        let event = events.recv_timeout(Duration::from_secs(10))?;
        if let Event::SearchFinished(finished) = event {
            let cancelled = finished.error.is_some_and(|e| e.code == "cancelled");
            assert!(finished.marker.is_some() || cancelled);
            break;
        }
    }

    desk.start_autosave();
    let edit = Edit::Nudge {
        placement: 0,
        dx: 1.0,
        dy: 0.0,
    };
    desk.with(|s| s.edit(0, &edit)).map_err(|e| e.code)?;
    loop {
        if let Event::Saved(saved) = events.recv_timeout(Duration::from_secs(5))? {
            assert!(saved.error.is_none());
            break;
        }
    }
    assert!(!desk.with(|s| Ok(s.is_dirty())).map_err(|e| e.code)?);

    // A second program is told why it cannot work.
    let second = Desk::new(&folder, |_| {});
    assert_eq!(code(second.orders()), Some("already_open".into()));
    desk.close().map_err(|e| e.code)?;
    assert!(!desk.orders().map_err(|e| e.code)?[0].interrupted);
    Ok(())
}

#[test]
fn a_file_waits_for_its_unit() -> TestResult {
    let (desk, events, _) = desk("unit");
    assert_eq!(
        code(desk.confirm_import(Unit::Inch)),
        Some("unknown_item".into())
    );
    assert_eq!(code(desk.import_dropped()), Some("unknown_item".into()));
    desk.drop_file(fixture("defect-no-unit.dxf"));
    let Event::FileDropped(file) = events.recv()? else {
        return Err("nothing was reported".into());
    };
    assert_eq!(file.file_name, "defect-no-unit.dxf");
    let result = desk.import_dropped().map_err(|e| e.code)?;
    assert!(matches!(result, ImportResult::UnitNeeded { .. }));
    let result = desk.confirm_import(Unit::Millimetre).map_err(|e| e.code)?;
    let ImportResult::Order { order } = result else {
        return Err("the answer was not used".into());
    };
    assert_eq!(order.file_name, "defect-no-unit.dxf");
    assert_eq!(
        code(desk.import(&fixture("defect-not-a-dxf.dxf"))),
        Some("import_not_dxf".into())
    );
    assert_eq!(
        code(desk.import(&fixture("missing.dxf"))),
        Some("file_io".into())
    );
    Ok(())
}

#[test]
fn only_what_the_user_saw_is_saved() -> TestResult {
    let (desk, events, folder) = desk("output");
    desk.import(&fixture("shirt-five-sizes.dxf"))
        .map_err(|e| e.code)?;
    let order = Quantities {
        size: "M".into(),
        colour: "Beyaz".into(),
        quantity: 10,
    };
    desk.change(|s| s.set_order(&[order])).map_err(|e| e.code)?;
    desk.start_planning().map_err(|e| e.code)?;
    while !matches!(
        events.recv_timeout(Duration::from_secs(90))?,
        Event::PlanFinished(_)
    ) {}
    let marker = desk.with(|s| Ok(s.markers_in_use()[0]));
    let marker = marker.map_err(|e| e.code)?;
    assert_eq!(code(desk.output_page(0, 1.0)), Some("unknown_item".into()));

    let texts = SheetTexts {
        title: "GM-214".into(),
        square: "Measure".into(),
        hint: "100 mm".into(),
        above: "above".into(),
        right: "right".into(),
        language: "en".into(),
    };
    let format = OutputFormat::Pdf {
        paper: PaperName::A4,
    };
    let view = desk.prepare_output(marker, format, texts);
    let view = view.map_err(|e| e.code)?;
    assert!(!desk.output_page(1, 0.5).map_err(|e| e.code)?.png.is_empty());

    let path = folder.join("marker.pdf");
    fs::write(&path, "an earlier file")?;
    let saved = desk.save_output(&path).map_err(|e| e.code)?;
    assert_eq!(saved.file_name, "marker.pdf");
    let content = fs::read(&path)?;
    assert!(content.starts_with(b"%PDF") && content.len() == view.bytes as usize);
    assert_eq!(
        code(desk.save_output(&folder.join("no folder/marker.pdf"))),
        Some("file_io".into())
    );

    let report = ReportText {
        title: "Cloth".into(),
        facts: Vec::new(),
        tables: Vec::new(),
        language: "en".into(),
    };
    let path = folder.join("report.pdf");
    desk.save_report(&path, report, ReportFormat::Pdf)
        .map_err(|e| e.code)?;
    assert!(fs::read(&path)?.starts_with(b"%PDF"));

    // The file shows a marker that does not exist any more.
    let nudge = Edit::Nudge {
        placement: 0,
        dx: 0.001,
        dy: 0.0,
    };
    desk.with(|s| s.edit(marker, &nudge)).map_err(|e| e.code)?;
    let path = folder.join("late.pdf");
    assert!(desk.save_output(&path).is_err() && !path.exists());
    let left = fs::read_dir(&folder)?.filter_map(Result::ok);
    assert!(
        left.map(|e| e.path())
            .all(|p| p.extension().is_none_or(|e| e != "tmp"))
    );
    Ok(())
}
