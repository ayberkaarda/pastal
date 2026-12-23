//! Orders whose saved values were damaged. The program may refuse them, but it
//! must not stop.
#![allow(clippy::expect_used)]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{LazyLock, atomic::AtomicBool},
};

use pastal_project::{Created, Library, view::Quantities};
use proptest::prelude::*;
use rusqlite::{Connection, types::Value};

struct Sample {
    library: Library,
    path: PathBuf,
    id: String,
    content: Vec<u8>,
    /// Table, column and row of every value.
    cells: Vec<(String, String, i64)>,
}

static SAMPLE: LazyLock<Sample> = LazyLock::new(|| {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("damaged");
    let _ = fs::remove_dir_all(&folder);
    let library = Library::open(&folder).expect("the folder can be used");
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/dxf/shirt-five-sizes.dxf");
    let content = fs::read(fixture).expect("the fixture exists");
    let created = library.create("shirt.dxf", content, None);
    let Ok(Created::Order(mut session)) = created else {
        unreachable!("the fixture is a pattern file")
    };
    let order = Quantities {
        size: "M".into(),
        colour: "Beyaz".into(),
        quantity: 10,
    };
    session.set_order(&[order]).expect("the order is valid");
    let job = session.plan_job(1).expect("nothing is missing");
    let plans = job.run(&AtomicBool::new(false), &|_| {});
    session
        .accept_plan(plans.expect("there is a plan"))
        .expect("nothing changed");
    let id = session.id().to_owned();
    session.close().expect("the file can be written");
    let path = folder.join(&id).with_extension("pastal");
    let content = fs::read(&path).expect("the file exists");
    let cells = cells(&path).expect("the file is a database");
    Sample {
        library,
        path,
        id,
        content,
        cells,
    }
});

fn cells(path: &Path) -> rusqlite::Result<Vec<(String, String, i64)>> {
    let file = Connection::open(path)?;
    let mut tables = file.prepare(
        "SELECT m.name, c.name FROM sqlite_master m, pragma_table_info(m.name) c
         WHERE m.type = 'table' AND m.name NOT LIKE 'sqlite_%'",
    )?;
    let columns = tables.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let columns: Vec<(String, String)> = columns.collect::<Result<_, _>>()?;
    let mut cells = Vec::new();
    for (table, column) in columns {
        let count = format!("SELECT count(*) FROM {table}");
        let count: i64 = file.query_row(&count, [], |row| row.get(0))?;
        cells.extend((0..count).map(|row| (table.clone(), column.clone(), row)));
    }
    Ok(cells)
}

/// Other characters that may stand in the middle of a saved text.
const TEXTS: [&str; 10] = [
    "0",
    "9",
    "-",
    "",
    "null",
    "[]",
    "{}",
    "\"",
    "99999999999",
    "ş",
];
const NUMBERS: [i64; 7] = [0, -1, 1, 1_000, i64::MAX, i64::MIN, 1 << 40];

fn damage(cell: usize, place: usize, value: usize) -> rusqlite::Result<()> {
    let file = Connection::open(&SAMPLE.path)?;
    file.pragma_update(None, "foreign_keys", false)?;
    file.pragma_update(None, "ignore_check_constraints", true)?;
    let (table, column, row) = &SAMPLE.cells[cell % SAMPLE.cells.len()];
    let read = format!("SELECT {column} FROM {table} LIMIT 1 OFFSET {row}");
    let old: Value = file.query_row(&read, [], |row| row.get(0))?;
    let new = match &old {
        Value::Text(text) => {
            let mut letters: Vec<String> = text.chars().map(String::from).collect();
            if let Some(count) = letters.len().checked_sub(1) {
                letters[place % (count + 1)] = TEXTS[value % TEXTS.len()].to_owned();
            }
            Value::Text(letters.concat())
        }
        Value::Integer(_) | Value::Null => Value::Integer(NUMBERS[value % NUMBERS.len()]),
        other => other.clone(),
    };
    // A value may be refused because it is not unique.
    let change = format!("UPDATE OR IGNORE {table} SET {column} = ?1 WHERE {column} IS ?2");
    file.execute(&change, [new, old])?;
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 300, ..ProptestConfig::default() })]

    #[test]
    fn damaged_values_never_stop_the_program(
        damages in prop::collection::vec((any::<usize>(), any::<usize>(), any::<usize>()), 1..4),
    ) {
        fs::write(&SAMPLE.path, &SAMPLE.content).expect("the file can be written");
        for (cell, place, value) in damages {
            damage(cell, place, value).expect("the file can be changed");
        }
        prop_assert_eq!(SAMPLE.library.orders().map(|o| o.len()).unwrap_or(1), 1);
        if let Ok(mut session) = SAMPLE.library.session(&SAMPLE.id) {
            let _ = session.view();
            let _ = session.report();
            for marker in 0..3 {
                let _ = session.shapes(marker);
                let _ = session.check(marker);
                let _ = session.drawing(marker);
            }
            let _ = session.save();
        }
    }
}
