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
use pastal_project::{Edit, view::Quantities};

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
        match events.recv_timeout(Duration::from_secs(10))? {
            Event::SearchFinished(finished) => {
                let cancelled = finished.error.is_some_and(|e| e.code == "cancelled");
                assert!(finished.marker.is_some() || cancelled);
                break;
            }
            _ => {}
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
