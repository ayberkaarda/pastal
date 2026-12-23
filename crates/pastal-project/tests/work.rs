//! From a pattern file to a valid marker, without a window.
#![allow(clippy::expect_used)]

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::AtomicBool,
    thread,
    time::Duration,
};

use pastal_model::{Answer, LayerUse, Unit};
use pastal_project::{
    Created, Direction, Edit, Library, Printed, ProjectError, Session,
    view::{
        Cloth, FlawArea, MarkerView, OriginName, OutputFormat, PaperName, Quantities, QuestionKind,
        RulesView, SheetTexts, SpreadingName, Stage, UnitDoubt, ViolationKind,
    },
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/dxf");
    fs::read(path.join(name)).expect("the fixture exists")
}

/// A new folder below the build folder.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    folder
}

fn create(library: &Library, name: &str) -> Result<Session, Box<dyn std::error::Error>> {
    match library.create(name, fixture(name), None)? {
        Created::Order(session) => Ok(*session),
        Created::UnitNeeded(question) => Err(format!("{question:?}").into()),
    }
}

fn quantity(size: &str, colour: &str, quantity: u32) -> Quantities {
    Quantities {
        size: size.into(),
        colour: colour.into(),
        quantity,
    }
}

/// An order for shirts with a plan.
fn planned(library: &Library) -> Result<Session, Box<dyn std::error::Error>> {
    let mut session = create(library, "shirt-five-sizes.dxf")?;
    session.set_order(&[
        quantity("M", "Beyaz", 40),
        quantity("L", "Beyaz", 20),
        quantity("M", "Lacivert", 20),
        quantity("L", "Lacivert", 10),
    ])?;
    let job = session.plan_job(2)?;
    let result = job.run(&AtomicBool::new(false), &|_| {})?;
    session.accept_plan(result)?;
    Ok(session)
}

fn kinds(marker: &MarkerView) -> Vec<ViolationKind> {
    marker.violations.iter().map(|v| v.kind).collect()
}

#[test]
fn a_shirt_goes_from_the_file_to_a_valid_marker() -> TestResult {
    let library = Library::open(&folder("whole"))?;
    let mut session = create(&library, "shirt-five-sizes.dxf")?;
    let view = session.view()?;
    assert_eq!(view.sizes, ["S", "M", "L", "XL", "XXL"]);
    assert_eq!((view.stage, view.open_questions), (Stage::Cloth, 0));

    session.set_order(&[quantity("M", "Beyaz", 40), quantity("L", "Beyaz", 20)])?;
    assert_eq!(session.view()?.stage, Stage::Plan);
    let result = session.plan_job(2)?.run(&AtomicBool::new(false), &|_| {})?;
    session.accept_plan(result)?;
    let view = session.view()?;
    assert_eq!(view.stage, Stage::Ready);
    let plans = view.plans.ok_or("there is no plan")?;
    let plan = &plans.plans[0];
    let cut: u32 = plan.garments.iter().map(|g| g.quantity).sum();
    assert!((60..=62).contains(&cut));
    assert!(
        plan.lays
            .iter()
            .all(|lay| lay.efficiency > 60.0 && !lay.too_long)
    );

    // Searching longer never makes a marker worse.
    let marker = session.markers_in_use()[0];
    let before = session.marker(marker)?.length;
    let result = session
        .search_job(marker, 1, 2)?
        .run(&AtomicBool::new(false), &|_| {})?;
    let after = session.accept_search(result)?;
    assert!(after.length <= before && after.violations.is_empty());
    let check = session.check(marker)?;
    assert_eq!(check.placed, check.needed);
    assert!(
        check
            .smallest_gap
            .is_some_and(|gap| gap >= check.required_gap - 0.1)
    );
    assert!(session.valid_marker(marker).is_ok());

    // Changes that touch the plan make it out of date, and nothing is lost.
    session.set_order(&[quantity("M", "Beyaz", 41), quantity("L", "Beyaz", 20)])?;
    assert_eq!(session.view()?.stage, Stage::Plan);
    assert!(matches!(
        session.valid_marker(marker),
        Err(ProjectError::Outdated)
    ));
    assert_eq!(session.marker(marker)?.placements, after.placements);
    Ok(())
}

#[test]
fn pieces_can_be_moved_by_hand() -> TestResult {
    let library = Library::open(&folder("editing"))?;
    let mut session = planned(&library)?;
    let marker = session.markers_in_use()[0];
    let start = session.marker(marker)?;
    let piece = &start.placements[0];
    let (x, y) = (piece.x, piece.y);

    // On top of another piece, far away from any free place.
    let other = &start.placements[1];
    let probe = session.probe(marker, 0, other.x, other.y, other.degrees)?;
    assert!(probe.iter().any(|v| v.kind == ViolationKind::Overlap));
    assert_eq!(session.marker(marker)?, start, "a probe changes nothing");

    let nudge = |dx, dy| Edit::Nudge {
        placement: 0,
        dx,
        dy,
    };
    let moved = session.edit(marker, &nudge(400.0, 0.0))?;
    assert!(!moved.violations.is_empty());
    assert!(matches!(
        session.valid_marker(marker),
        Err(ProjectError::NotValid(_))
    ));
    assert!(session.report().is_err());
    assert_eq!(session.view()?.stage, Stage::Marker);
    let back = session.edit(marker, &Edit::PutBack { placement: 0 })?;
    assert_eq!((back.placements[0].x, back.placements[0].y), (x, y));
    assert!(back.violations.is_empty());

    // Beyond the end it is free. Sliding back brings it to its neighbours.
    let end = back.length;
    let far = Edit::Move {
        placement: 0,
        x: end + 1_000.0,
        y,
    };
    let far = session.edit(marker, &far)?;
    assert!(far.violations.is_empty() && far.length > end);
    let slid = session.edit(
        marker,
        &Edit::Slide {
            placement: 0,
            direction: Direction::Left,
        },
    )?;
    assert!(slid.violations.is_empty(), "{:?}", slid.violations);
    assert!(slid.placements[0].x < far.placements[0].x - 100.0);
    let closer = session.edit(marker, &nudge(-0.2, 0.0))?;
    assert!(!closer.violations.is_empty(), "it stopped too early");
    // A drop with a small conflict moves by itself until it only touches.
    let (x, y) = (closer.placements[0].x - 4.0, closer.placements[0].y);
    let snapped = session.edit(marker, &Edit::Move { placement: 0, x, y })?;
    assert!(snapped.violations.is_empty(), "{:?}", snapped.violations);

    // An angle that is not allowed is shown, not refused.
    let turned = session.edit(
        marker,
        &Edit::Rotate {
            placement: 0,
            degrees: 30.0,
        },
    )?;
    assert!(kinds(&turned).contains(&ViolationKind::Orientation));

    // All the way back and forth again.
    let mut view = turned.clone();
    while view.can_undo {
        view = session.edit(marker, &Edit::Undo)?;
    }
    assert_eq!(view.placements, start.placements);
    while view.can_redo {
        view = session.edit(marker, &Edit::Redo)?;
    }
    assert_eq!(view.placements, turned.placements);

    let lock = |locked| Edit::Lock {
        placements: vec![0],
        locked,
    };
    session.edit(marker, &lock(true))?;
    let refused = session.edit(marker, &nudge(1.0, 0.0));
    assert!(matches!(refused, Err(ProjectError::Locked)));
    // It is locked in a wrong direction, so nothing can be built around it.
    let search = session.search_job(marker, 1, 1)?;
    let result = search.run(&AtomicBool::new(false), &|_| {});
    assert_eq!(result.err().map(|e| e.code()), Some("nest_locked"));
    session.edit(marker, &lock(false))?;
    assert!(session.edit(marker, &nudge(1.0, 0.0)).is_ok());
    for wrong in [f64::NAN, f64::INFINITY, 1e300] {
        assert!(session.edit(marker, &nudge(wrong, 0.0)).is_err());
        assert!(session.probe(marker, 0, wrong, 0.0, 0.0).is_err());
    }
    assert!(
        session
            .edit(marker, &Edit::PutBack { placement: 9_999 })
            .is_err()
    );
    Ok(())
}

#[test]
fn questions_are_asked_and_answers_can_be_taken_back() -> TestResult {
    let library = Library::open(&folder("questions"))?;
    let content = fixture("defect-no-unit.dxf");
    let Created::UnitNeeded(question) = library.create("a.dxf", content.clone(), None)? else {
        return Err("the unit was guessed".into());
    };
    assert_eq!(
        (question.doubt, question.choices.len()),
        (UnitDoubt::Missing, 3)
    );
    assert!(library.orders()?.is_empty(), "nothing is saved yet");
    let created = library.create("a.dxf", content, Some(Unit::Millimetre))?;
    let Created::Order(mut session) = created else {
        return Err("the answer was not used".into());
    };
    let before = session.view()?.pieces[0].length;
    session.set_unit(Unit::Centimetre)?;
    assert!((session.view()?.pieces[0].length - before * 10.0).abs() < 0.01);

    let mut session = create(&library, "defect-no-grain-line.dxf")?;
    let view = session.view()?;
    assert_eq!((view.stage, view.open_questions), (Stage::Patterns, 1));
    let index = view.pieces.iter().position(|p| !p.open.is_empty());
    let index = index.ok_or("nothing was asked")?;
    let piece = u32::try_from(index)?;
    let refused = session.plan_job(1).map(drop);
    assert!(matches!(refused, Err(ProjectError::OpenQuestions(1))));
    let wrong = session.answer(&[piece], QuestionKind::Grain, Answer::GapIsRight);
    assert!(matches!(wrong, Err(ProjectError::Answer)));

    // The grain runs across the drawing.
    session.answer(&[piece], QuestionKind::Grain, Answer::Grain(90_000))?;
    let turned = session.view()?;
    assert_eq!(turned.open_questions, 0);
    assert_eq!(turned.pieces[index].length, view.pieces[index].width);
    session.take_back(&[piece], QuestionKind::Grain)?;
    assert_eq!(session.view()?.pieces, view.pieces);
    session.answer(&[piece], QuestionKind::Grain, Answer::LeaveOut)?;
    assert!(!session.view()?.pieces[index].included);
    session.take_back(&[piece], QuestionKind::Grain)?;
    assert_eq!(session.view()?.pieces, view.pieces);

    let mut session = create(&library, "defect-unknown-layers.dxf")?;
    let lines =
        |session: &Session| -> usize { session.drawings().iter().map(|d| d.lines.len()).sum() };
    assert_eq!(session.view()?.open_questions, 2);
    let before = lines(&session);
    session.set_layer("42", LayerUse::Marks)?;
    session.set_layer("KALEM", LayerUse::Ignore)?;
    assert_eq!(session.view()?.open_questions, 0);
    assert_eq!(lines(&session), before + 2);
    session.set_layer("42", LayerUse::Ignore)?;
    assert_eq!(lines(&session), before);
    assert!(session.set_layer("43", LayerUse::Marks).is_err());
    Ok(())
}

#[test]
fn cloth_and_order_are_checked() -> TestResult {
    let library = Library::open(&folder("cloth"))?;
    let mut session = planned(&library)?;
    let marker = session.markers_in_use()[0];
    let cloth = session.view()?.cloth;
    session.set_cloth(&cloth)?;
    let outdated = |session: &mut Session| -> Result<bool, ProjectError> {
        Ok(session.view()?.plans.is_none_or(|p| p.outdated))
    };
    assert!(!outdated(&mut session)?, "nothing was changed");

    let changes: [fn(&mut Cloth); 6] = [
        |c| c.width = f64::NAN,
        |c| c.width = 10.0,
        |c| c.selvedge = 900.0,
        |c| c.shrinkage_length = 80.0,
        |c| c.repeat_x = Some(0.0),
        |c| c.min_gap = -1.0,
    ];
    for change in changes {
        let mut wrong = cloth.clone();
        change(&mut wrong);
        assert!(session.set_cloth(&wrong).is_err());
    }
    assert!(session.set_order(&[quantity("9XL", "Beyaz", 1)]).is_err());
    assert!(session.set_order(&[quantity("M", " ", 1)]).is_err());

    // A flaw in the middle of the marker is judged at once.
    let mut flawed = cloth.clone();
    flawed.flaws.push(FlawArea {
        x: 300.0,
        y: 300.0,
        length: 300.0,
        width: 300.0,
    });
    session.set_cloth(&flawed)?;
    assert!(outdated(&mut session)?);
    let view = session.marker(marker)?;
    assert!(kinds(&view).contains(&ViolationKind::Flaw));
    let pieces: Vec<u32> = (0..u32::try_from(session.view()?.pieces.len())?).collect();
    let rules = RulesView {
        any_quarter_turn: false,
        max_tilt: 1.0,
        matched: false,
        accepts_flaws: true,
    };
    session.set_rules(&pieces, rules)?;
    assert!(session.marker(marker)?.violations.is_empty());

    // Planning again starts from the markers that are there.
    let old = session.marker(marker)?;
    let result = session.plan_job(2)?.run(&AtomicBool::new(false), &|_| {})?;
    session.accept_plan(result)?;
    for marker in session.markers_in_use() {
        let new = session.marker(marker)?;
        assert!(new.violations.is_empty());
        if new.ratio == old.ratio {
            assert!(new.length <= old.length + 0.1);
        }
    }

    // Work that was prepared before a change is not accepted.
    let job = session.search_job(marker, 1, 1)?;
    session.set_name("Başka ad")?;
    let result = job.run(&AtomicBool::new(true), &|_| {});
    if let Ok(result) = result {
        assert!(matches!(
            session.accept_search(result),
            Err(ProjectError::Changed)
        ));
    }
    Ok(())
}

#[test]
fn everything_is_there_after_opening_again() -> TestResult {
    let path = folder("again");
    let library = Library::open(&path)?;
    assert!(matches!(
        Library::open(&path),
        Err(ProjectError::AlreadyOpen)
    ));
    let mut session = planned(&library)?;
    let id = session.id().to_owned();
    let marker = session.markers_in_use()[0];
    let edit = Edit::Nudge {
        placement: 0,
        dx: 5.0,
        dy: 0.0,
    };
    session.edit(marker, &edit)?;
    assert!(session.is_dirty());
    session.save()?;
    assert!(!session.is_dirty());
    let project = session.project().clone();
    drop(session);

    // It was not closed, so the program was interrupted.
    let cards = library.orders()?;
    assert_eq!(cards.len(), 1);
    assert!(cards[0].interrupted && cards[0].problem.is_none());
    assert_eq!(cards[0].garments, 90);
    let mut session = library.session(&id)?;
    assert_eq!(session.project(), &project);
    let earlier = session.checkpoints()?;
    assert!(!earlier.is_empty());
    session.restore(earlier[0].id)?;
    assert!(session.project().plans.is_none());
    session.restore(session.checkpoints()?[0].id)?;
    assert_eq!(session.project(), &project);
    session.close()?;
    assert!(!library.orders()?[0].interrupted);

    for id in ["", "..", "../1", "C:1", "12a", "999"] {
        assert!(matches!(library.session(id), Err(ProjectError::Unknown)));
    }
    fs::write(path.join("5.pastal"), "something else")?;
    let cards = library.orders()?;
    assert_eq!(cards.len(), 2);
    assert!(
        cards
            .iter()
            .any(|c| c.problem.as_deref() == Some("file_not_a_project"))
    );
    Ok(())
}

/// Not a test of its own: the test below starts this one in another process
/// and kills it.
#[test]
fn work_until_killed() -> TestResult {
    let Some(path) = std::env::var_os("PASTAL_WORK_UNTIL_KILLED") else {
        return Ok(());
    };
    let library = Library::open(Path::new(&path))?;
    let mut session = library.session(&library.orders()?[0].id)?;
    let marker = session.markers_in_use()[0];
    loop {
        for placement in 0..4 {
            session.edit(
                marker,
                &Edit::Nudge {
                    placement,
                    dx: 1.0,
                    dy: 0.0,
                },
            )?;
            session.save()?;
        }
    }
}

#[test]
fn a_killed_program_loses_nothing_that_was_saved() -> TestResult {
    let path = folder("killed");
    let library = Library::open(&path)?;
    let mut session = planned(&library)?;
    let marker = session.markers_in_use()[0];
    let start = session.marker(marker)?;
    session.close()?;
    drop(library);

    let mut child = Command::new(std::env::current_exe()?)
        .args(["--exact", "work_until_killed"])
        .env("PASTAL_WORK_UNTIL_KILLED", &path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    thread::sleep(Duration::from_secs(3));
    child.kill()?;
    child.wait()?;

    let library = Library::open(&path)?;
    let card = &library.orders()?[0];
    assert!(card.interrupted);
    let mut session = library.session(&card.id)?;
    let found = session.marker(marker)?;
    let moved: Vec<f64> = (0..4)
        .map(|i| found.placements[i].x - start.placements[i].x)
        .collect();
    assert!(moved[0] >= 1.0, "nothing was saved: {moved:?}");
    // The edits went round in circles, so a whole state has this form.
    assert!(moved.windows(2).all(|w| w[0] >= w[1] - 1e-6), "{moved:?}");
    assert!(moved[0] - moved[3] <= 1.0 + 1e-6, "{moved:?}");
    assert_eq!(found.placements[4..], start.placements[4..]);
    Ok(())
}

fn print(
    session: &mut Session,
    marker: u32,
    format: OutputFormat,
) -> Result<Printed, ProjectError> {
    let (valid, drawing) = session.drawing(marker)?;
    let texts = SheetTexts {
        title: "GM-214".into(),
        square: "Önce bu kareyi ölç".into(),
        hint: String::new(),
        above: "üstünde".into(),
        right: "sağında".into(),
        language: "tr".into(),
    };
    Printed::new(marker, valid, &drawing, format, texts)
}

#[test]
fn a_printed_marker_is_remembered_until_it_changes() -> TestResult {
    let library = Library::open(&folder("printed"))?;
    let mut session = planned(&library)?;
    let marker = session.markers_in_use()[0];
    let pdf = OutputFormat::Pdf {
        paper: PaperName::A3,
    };
    let printed = print(&mut session, marker, pdf)?;
    let sheets = printed.view().sheets.ok_or("there are no sheets")?;
    let picture = printed.page(sheets.rows * sheets.columns, 0.5)?;
    assert!(picture.png()?.starts_with(b"\x89PNG"));
    assert!(printed.page(sheets.rows * sheets.columns + 1, 0.5).is_err());

    session.save()?;
    session.accept_printed(&printed)?;
    assert!(session.is_dirty());
    session.save()?;
    for marker in session.markers_in_use() {
        let printed = print(&mut session, marker, pdf)?;
        session.accept_printed(&printed)?;
    }
    session.save()?;
    assert!(library.orders()?[0].exported);

    // Locking a piece changes nothing on paper, moving one does.
    session.edit(
        marker,
        &Edit::Lock {
            placements: vec![0],
            locked: true,
        },
    )?;
    assert!(session.project().markers[marker as usize].exported);
    session.edit(
        marker,
        &Edit::Lock {
            placements: vec![0],
            locked: false,
        },
    )?;
    let x = session.marker(marker)?.placements[0].x;
    session.edit(
        marker,
        &Edit::Nudge {
            placement: 0,
            dx: 10_000.0 - x,
            dy: 0.0,
        },
    )?;
    assert!(!session.project().markers[marker as usize].exported);
    assert!(session.accept_printed(&printed).is_err());
    Ok(())
}

#[test]
fn a_plotter_file_is_shown_from_its_content() -> TestResult {
    let library = Library::open(&folder("plotted"))?;
    let mut session = planned(&library)?;
    let marker = session.markers_in_use()[0];
    let format = |pen| OutputFormat::Plotter {
        pen,
        speed: None,
        origin: OriginName::Corner,
        frame: Some(1_000.0),
    };
    let printed = print(&mut session, marker, format(2))?;
    let plot = printed.view().plot.as_ref().ok_or("there is no plot")?;
    let frames = (printed.view().length / 1_000.0).ceil() as usize;
    assert_eq!((plot.len(), printed.extension()), (frames, "plt"));
    assert!(printed.page(0, 1.0).is_err());
    assert!(matches!(
        print(&mut session, marker, format(9)),
        Err(ProjectError::Input { field: "pen", .. })
    ));
    Ok(())
}

#[test]
fn the_report_adds_up() -> TestResult {
    for spreading in [SpreadingName::FaceUp, SpreadingName::FaceToFace] {
        let library = Library::open(&folder("report"))?;
        let mut session = create(&library, "shirt-five-sizes.dxf")?;
        let cloth = session.view()?.cloth;
        session.set_cloth(&Cloth { spreading, ..cloth })?;
        session.set_order(&[
            quantity("M", "Beyaz", 40),
            quantity("L", "Beyaz", 20),
            quantity("M", "Lacivert", 20),
        ])?;
        let result = session.plan_job(2)?.run(&AtomicBool::new(false), &|_| {})?;
        session.accept_plan(result)?;
        let report = session.report()?;
        let view = session.view()?;
        let plans = view.plans.ok_or("there is no plan")?;
        assert!((report.cloth - plans.plans[0].cloth).abs() < 1e-6);
        let close = |a: f64, b: f64| (a - b).abs() < 1e-6 * b.abs().max(1.0);
        let colours: f64 = report.colours.iter().map(|c| c.cloth).sum();
        assert!(close(colours, report.cloth));
        let parts = report.pieces_area + report.gaps_area + report.ends_area;
        assert!(close(parts, report.cloth * report.width));
        assert!(report.gaps_area > 0.0 && (1.0..60.0).contains(&report.waste));
        assert_eq!(report.ordered, 80);
        // Every garment gets all of its pieces.
        let included = view.pieces.iter().filter(|p| p.included);
        let needed: u32 = included
            .map(|piece| {
                let size = piece.size.as_deref().unwrap_or_default();
                let garments = plans.plans[0].garments.iter().filter(|g| g.size == size);
                (piece.as_drawn + piece.mirrored) * garments.map(|g| g.quantity).sum::<u32>()
            })
            .sum();
        assert_eq!(report.piece_count, needed, "{spreading:?}");
    }
    Ok(())
}
