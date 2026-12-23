//! Project files: nothing is lost, and nothing is destroyed.
#![allow(clippy::expect_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use pastal_geom::{
    Outline, Point, Pose, Rotation, Um,
    validator::{Flaw, Marker, PieceId, Placement, StripeRule, StripeTarget},
};
use pastal_model::{
    Answer, Grain, InnerLine, Lay, LayMarker, LayerUse, LeftOut, LineKind, Nap, Note, OrderLine,
    PatternPiece, PieceRules, Plan, PlanSet, Planned, Project, ProjectPiece, Quantity, Question,
    SolverRun, StylePiece, Unit, UnknownLayer,
};
use pastal_store::{Store, StoreError, VERSION};
use proptest::prelude::*;
use rusqlite::Connection;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A path in a new folder below the build folder.
fn file(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "{name}-{}-{:?}",
        std::process::id(),
        thread::current().id()
    ));
    let _ = fs::remove_file(folder.join("order.pastal"));
    fs::create_dir_all(&folder).expect("the build folder can be written");
    folder.join("order.pastal")
}

/// A project that uses every field.
fn full(number: u32) -> Project {
    let outline = Outline::rectangle(Point::new(0, 0), Point::from_mm(400, 200));
    let outline = outline.expect("a rectangle is simple");
    let ratio = BTreeMap::from([("M".to_owned(), 2)]);
    let mut project = Project::new("GM-214 klasik gömlek".into());
    project.source.file_name = "GM-214.dxf".into();
    project.source.unit = Some(Unit::Centimetre);
    project.source.layers.push(UnknownLayer {
        name: "90".into(),
        elements: 10,
        decision: Some(LayerUse::Marks),
    });
    project.pieces.push(ProjectPiece {
        piece: StylePiece {
            pattern: PatternPiece {
                name: "ÖN BEDEN".into(),
                size: Some("M".into()),
                material: Some("ANA".into()),
                quantity: Quantity {
                    as_drawn: 1,
                    mirrored: 1,
                },
                outline: outline.clone(),
                grain: Grain::Assumed,
                notches: vec![],
                drill_holes: vec![],
                lines: vec![InnerLine {
                    kind: LineKind::Internal,
                    points: vec![Point::from_mm(1, 1), Point::from_mm(9, 9)],
                    closed: false,
                }],
                stripe_points: vec![Point::from_mm(5, 5)],
                plaid_points: vec![],
                notes: vec!["not".into()],
            },
            rules: PieceRules {
                any_quarter_turn: true,
                max_tilt: 1_000,
                stripe: Some(StripeRule {
                    reference: Point::from_mm(5, 5),
                    target: StripeTarget::Shared(0),
                }),
                min_quality: 1,
            },
        },
        included: true,
        open: vec![Question::Grain],
        answered: vec![(Question::Quantity, Answer::LeaveOut)],
    });
    project.notes.push(Note {
        piece: Some(PieceId(0)),
        kind: "gap_closed".into(),
        values: BTreeMap::from([("gap".into(), "1,8".into())]),
    });
    project.left_out.push(LeftOut {
        block: "LOGO".into(),
        reason: "no_outline".into(),
    });
    project.fabric.nap = Nap::PerGarment;
    project.fabric.repeat_x = Some(Um::from_mm(80));
    project.fabric.flaws.push(Flaw {
        outline,
        quality: 0,
    });
    project.order.push(OrderLine {
        size: "M".into(),
        colour: "Beyaz".into(),
        quantity: number,
    });
    project.min_gap = Um(number.into());
    let lay = Lay {
        ratio: ratio.clone(),
        marker_length: Um::from_mm(900),
        plies: BTreeMap::from([("Beyaz".into(), 40)]),
    };
    project.plans = Some(PlanSet {
        planned: Planned {
            plans: vec![Plan {
                lays: vec![lay],
                fabric: Um::from_mm(37_600),
                end_loss: Um::from_mm(1_600),
                garments: project.order.clone(),
            }],
            all_ratios: true,
            proven: true,
            stable: true,
            nested: 1,
        },
        chosen: 0,
        outdated: true,
    });
    let placement = |copy, x| Placement {
        piece: PieceId(0),
        copy,
        pose: Pose {
            mirrored: copy == 1,
            rotation: Rotation::from_millidegrees(179_500),
            position: Point::new(x, -77),
        },
    };
    project.markers.push(LayMarker {
        ratio,
        marker: Marker {
            length: Um::from_mm(900),
            placements: (0..200)
                .map(|i| placement(i, i64::from(i) * 1_000))
                .collect(),
        },
        locked: BTreeSet::from([(PieceId(0), 1)]),
        run: Some(SolverRun {
            seed: u64::MAX,
            restarts: 12,
            moves: None,
            spent_ms: 78_000,
            engine_version: "1".into(),
        }),
        exported: true,
    });
    project
}

#[test]
fn everything_comes_back() -> TestResult {
    let path = file("everything");
    let project = full(60);
    drop(Store::create(&path, &project, b"0\nSECTION\n")?);
    let mut store = Store::open(&path)?;
    assert_eq!(store.load()?, project);
    assert_eq!(store.source()?, b"0\nSECTION\n");

    // Saving again replaces, it does not add.
    let changed = full(61);
    store.save(&changed)?;
    assert_eq!(store.load()?, changed);
    let empty = Project::new("boş".into());
    store.save(&empty)?;
    let loaded = store.load()?;
    assert!(loaded.pieces.is_empty() && loaded.markers.is_empty() && loaded.plans.is_none());
    Ok(())
}

#[test]
fn an_interrupted_session_is_noticed_and_earlier_states_are_kept() -> TestResult {
    let path = file("session");
    let mut store = Store::create(&path, &full(1), b"")?;
    assert!(!store.overview()?.interrupted);
    store.set_in_use(true)?;
    for number in 1..=25 {
        store.add_checkpoint(&full(number))?;
    }
    store.save(&full(30))?;
    drop(store);

    let store = Store::open(&path)?;
    assert!(store.overview()?.interrupted);
    store.set_in_use(false)?;
    assert!(!store.overview()?.interrupted);
    let checkpoints = store.checkpoints()?;
    assert_eq!(checkpoints.len(), 20);
    assert_eq!(store.checkpoint(checkpoints[0].id)?, full(25));
    assert_eq!(store.checkpoint(checkpoints[19].id)?, full(6));
    Ok(())
}

#[test]
fn a_file_of_a_newer_program_is_not_touched() -> TestResult {
    let path = file("newer");
    drop(Store::create(&path, &full(1), b"")?);
    Connection::open(&path)?.pragma_update(None, "user_version", 99)?;
    let before = fs::read(&path)?;
    let result = Store::open(&path);
    assert!(matches!(result, Err(StoreError::Newer { found }) if found > VERSION));
    assert_eq!(fs::read(&path)?, before);
    Ok(())
}

#[test]
fn other_files_are_refused_and_not_touched() -> TestResult {
    let path = file("other");
    fs::write(&path, "0\nSECTION\n2\nHEADER\n".repeat(200))?;
    let before = fs::read(&path)?;
    assert!(matches!(Store::open(&path), Err(StoreError::NotAProject)));
    assert!(Store::create(&path, &full(1), b"").is_err());
    assert_eq!(fs::read(&path)?, before);

    let database = path.with_file_name("other.db");
    let _ = fs::remove_file(&database);
    Connection::open(&database)?.execute_batch("CREATE TABLE a (b)")?;
    let result = Store::open(&database);
    assert!(matches!(result, Err(StoreError::NotAProject)));
    assert!(Store::open(&path.with_file_name("missing.pastal")).is_err());
    Ok(())
}

/// Not a test of its own: the test below starts this one in another process
/// and kills it.
#[test]
fn save_until_killed() -> TestResult {
    let Some(path) = env::var_os("PASTAL_SAVE_UNTIL_KILLED") else {
        return Ok(());
    };
    let mut store = Store::open(&PathBuf::from(path))?;
    for number in 2.. {
        store.save(&full(number))?;
    }
    Ok(())
}

#[test]
fn a_killed_program_leaves_a_whole_project() -> TestResult {
    let path = file("killed");
    drop(Store::create(&path, &full(1), b"content")?);
    let mut last = 1;
    let mut progress = 0;
    for round in 0..12u64 {
        let mut child = Command::new(env::current_exe()?)
            .args(["--exact", "save_until_killed"])
            .env("PASTAL_SAVE_UNTIL_KILLED", &path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        thread::sleep(Duration::from_millis(150 + round * 37));
        child.kill()?;
        child.wait()?;
        let project = Store::open(&path)?.load()?;
        let number = project.order[0].quantity;
        // One state, not a mixture of two.
        assert_eq!(project, full(number));
        progress += u32::from(number != last);
        last = number;
    }
    // Otherwise the child was killed before it did anything.
    assert!(progress >= 6, "only {progress} rounds saved something");
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(150))]

    /// A damaged file gives an error or a project, but never a panic.
    #[test]
    fn damaged_files_do_not_stop_the_program(
        damage in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..60),
    ) {
        let path = file("damaged");
        drop(Store::create(&path, &full(3), b"content"));
        let mut bytes = fs::read(&path)?;
        for (index, value) in damage {
            let index = index.index(bytes.len());
            bytes[index] = value;
        }
        fs::write(&path, bytes)?;
        if let Ok(store) = Store::open(&path) {
            let _ = store.overview();
            let _ = store.checkpoints();
        }
    }
}
