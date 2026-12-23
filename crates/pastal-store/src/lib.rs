//! SQLite project files with forward migrations.
//!
//! Every save is one transaction. If the program or the computer stops in the
//! middle of it, SQLite goes back to the state before.

mod schema;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use pastal_geom::{
    Point, Pose, Rotation, Um,
    validator::{Marker, PieceId, Placement},
};
use pastal_model::{
    LayMarker, OrderLine, PlanSet, Project, ProjectPiece, SolverRun, Source, StylePiece,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};
use serde::{Serialize, de::DeserializeOwned};
use thiserror::Error;

/// The newest version of the file format that this program knows.
pub const VERSION: usize = schema::MIGRATIONS.len();
/// Marks the file as a project of this program ("PSTL").
const APPLICATION_ID: i32 = 0x5053_544C;
/// Earlier states that are kept.
const HISTORY: usize = 20;

/// Why a project file cannot be used.
#[derive(Debug, Error)]
pub enum StoreError {
    /// A newer version of the program wrote the file. It was not changed.
    #[error("the file has version {found}, but this program only knows version {VERSION}")]
    Newer {
        /// The version of the file.
        found: usize,
    },
    /// The file is something else.
    #[error("this is not a PASTAL project")]
    NotAProject,
    /// The content contradicts itself.
    #[error("the project file is damaged: {0}")]
    Damaged(String),
    /// The file cannot be created.
    #[error(transparent)]
    File(#[from] io::Error),
    /// SQLite failed, for example because the disk is full.
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {
        Self::Damaged(error.to_string())
    }
}

/// An open project file.
#[derive(Debug)]
pub struct Store {
    connection: Connection,
}

/// A state that the user can go back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checkpoint {
    /// Its number.
    pub id: i64,
    /// Milliseconds since 1970.
    pub saved_at: i64,
}

/// What a list of projects shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overview {
    /// The project.
    pub project: Project,
    /// Milliseconds since 1970.
    pub saved_at: i64,
    /// Whether the program ended without closing the project.
    pub interrupted: bool,
}

impl Store {
    /// Creates a project file.
    ///
    /// # Errors
    ///
    /// Fails if there is a file already, or if it cannot be written.
    pub fn create(path: &Path, project: &Project, content: &[u8]) -> Result<Self, StoreError> {
        // Fails if the file exists. SQLite accepts an empty file as a new one.
        File::create_new(path)?;
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection = Connection::open_with_flags(path, flags)?;
        connection.pragma_update(None, "application_id", APPLICATION_ID)?;
        let mut store = Self::prepare(connection)?;
        store.save(project)?;
        store.set_source(&project.source, content)?;
        Ok(store)
    }

    /// Opens a project file and brings it to the newest version.
    ///
    /// # Errors
    ///
    /// Fails for other files and for files of a newer program. Both stay as
    /// they are.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection = Connection::open_with_flags(path, flags)?;
        let read = |name: &str| connection.pragma_query_value(None, name, |row| row.get(0));
        let application: i32 = match read("application_id") {
            Err(rusqlite::Error::SqliteFailure(error, _))
                if error.code == rusqlite::ErrorCode::NotADatabase =>
            {
                return Err(StoreError::NotAProject);
            }
            other => other?,
        };
        if application != APPLICATION_ID {
            return Err(StoreError::NotAProject);
        }
        Self::prepare(connection)
    }

    fn prepare(mut connection: Connection) -> Result<Self, StoreError> {
        let found: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let found = usize::try_from(found)
            .map_err(|_| StoreError::Damaged("the version is negative".into()))?;
        if found > VERSION {
            return Err(StoreError::Newer { found });
        }
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        // A damaged or foreign file must not run functions from its schema.
        connection.pragma_update(None, "trusted_schema", false)?;
        for (index, step) in schema::MIGRATIONS.iter().enumerate().skip(found) {
            let transaction = connection.transaction()?;
            transaction.execute_batch(step)?;
            transaction.pragma_update(None, "user_version", index as i64 + 1)?;
            transaction.commit()?;
        }
        Ok(Self { connection })
    }

    /// Writes the whole project.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written. The file then keeps its last state.
    pub fn save(&mut self, project: &Project) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        write(&transaction, project)?;
        transaction.commit()?;
        Ok(())
    }

    /// Stores the pattern file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written.
    pub fn set_source(&mut self, source: &Source, content: &[u8]) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT OR REPLACE INTO source VALUES (1, ?1, ?2, ?3, ?4)",
            params![
                source.file_name,
                json(&source.unit)?,
                json(&source.layers)?,
                content
            ],
        )?;
        Ok(())
    }

    /// The pattern file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read.
    pub fn source(&self) -> Result<Vec<u8>, StoreError> {
        let query = "SELECT content FROM source";
        Ok(self.connection.query_row(query, [], |row| row.get(0))?)
    }

    /// Reads the project.
    ///
    /// # Errors
    ///
    /// Fails if the content cannot be understood.
    pub fn load(&self) -> Result<Project, StoreError> {
        Ok(self.overview()?.project)
    }

    /// Reads the project with the facts about its last save.
    ///
    /// # Errors
    ///
    /// Fails if the content cannot be understood.
    pub fn overview(&self) -> Result<Overview, StoreError> {
        let c = &self.connection;
        let row = c
            .query_row("SELECT * FROM project", [], |row| {
                Ok((
                    row.get::<_, String>("name")?,
                    row.get::<_, String>("spreading")?,
                    row.get::<_, i64>("min_gap")?,
                    row.get::<_, String>("room")?,
                    row.get::<_, i64>("saved_at")?,
                    row.get::<_, bool>("in_use")?,
                ))
            })
            .optional()?;
        let Some((name, spreading, min_gap, room, saved_at, in_use)) = row else {
            return Err(StoreError::Damaged("it has no project".into()));
        };
        let mut project = Project::new(name);
        project.spreading = parse(&spreading)?;
        project.min_gap = Um(min_gap);
        project.room = parse(&room)?;
        let source = c
            .query_row("SELECT file_name, unit, layers FROM source", [], |row| {
                let text = |index: usize| row.get::<_, String>(index);
                Ok((text(0)?, text(1)?, text(2)?))
            })
            .optional()?;
        if let Some((file_name, unit, layers)) = source {
            project.source = Source {
                file_name,
                unit: parse(&unit)?,
                layers: parse(&layers)?,
            };
        }
        let fabric: String = c.query_row("SELECT definition FROM fabric", [], |row| row.get(0))?;
        project.fabric = parse(&fabric)?;
        self.read_pieces(&mut project)?;
        self.read_order(&mut project)?;
        self.read_markers(&mut project)?;
        Ok(Overview {
            project,
            saved_at,
            interrupted: in_use,
        })
    }

    fn read_pieces(&self, project: &mut Project) -> Result<(), StoreError> {
        let mut query = self.connection.prepare(
            "SELECT id, included, rules, decisions, pattern
             FROM piece JOIN piece_geometry ON piece.id = piece_geometry.piece ORDER BY id",
        )?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            if row.get::<_, usize>(0)? != project.pieces.len() {
                return Err(StoreError::Damaged("a piece is missing".into()));
            }
            let (open, answered) = parse(&row.get::<_, String>(3)?)?;
            project.pieces.push(ProjectPiece {
                piece: StylePiece {
                    pattern: parse(&row.get::<_, String>(4)?)?,
                    rules: parse(&row.get::<_, String>(2)?)?,
                },
                included: row.get(1)?,
                open,
                answered,
            });
        }
        let mut query = self
            .connection
            .prepare("SELECT kind, content FROM import_note ORDER BY position")?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let content: String = row.get(1)?;
            if row.get::<_, String>(0)? == "note" {
                project.notes.push(parse(&content)?);
            } else {
                project.left_out.push(parse(&content)?);
            }
        }
        Ok(())
    }

    fn read_order(&self, project: &mut Project) -> Result<(), StoreError> {
        let mut query = self
            .connection
            .prepare("SELECT size, colour, quantity FROM order_line ORDER BY position")?;
        let lines = query.query_map([], |row| {
            Ok(OrderLine {
                size: row.get(0)?,
                colour: row.get(1)?,
                quantity: row.get(2)?,
            })
        })?;
        project.order = lines.collect::<Result<_, _>>()?;
        let plan = self
            .connection
            .query_row(
                "SELECT chosen, planned, outdated FROM cut_plan",
                [],
                |row| {
                    Ok((
                        row.get::<_, usize>(0)?,
                        row.get::<_, String>(1)?,
                        row.get(2)?,
                    ))
                },
            )
            .optional()?;
        if let Some((chosen, planned, outdated)) = plan {
            let set = PlanSet {
                planned: parse(&planned)?,
                chosen,
                outdated,
            };
            if chosen >= set.planned.plans.len() {
                return Err(StoreError::Damaged("the chosen plan is missing".into()));
            }
            project.plans = Some(set);
        }
        Ok(())
    }

    fn read_markers(&self, project: &mut Project) -> Result<(), StoreError> {
        let c = &self.connection;
        let mut markers: BTreeMap<usize, LayMarker> = BTreeMap::new();
        let mut query = c.prepare("SELECT id, ratio, length, exported FROM marker")?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let marker = LayMarker {
                ratio: parse(&row.get::<_, String>(1)?)?,
                marker: Marker {
                    length: Um(row.get(2)?),
                    placements: Vec::new(),
                },
                locked: BTreeSet::new(),
                run: None,
                exported: row.get(3)?,
            };
            markers.insert(row.get(0)?, marker);
        }
        let lost = || StoreError::Damaged("a marker is missing".into());
        let mut query = c.prepare("SELECT * FROM placement ORDER BY marker, position")?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let marker = markers.get_mut(&row.get("marker")?).ok_or_else(lost)?;
            let piece = PieceId(row.get("piece")?);
            let copy = row.get("copy")?;
            marker.marker.placements.push(Placement {
                piece,
                copy,
                pose: Pose {
                    mirrored: row.get("mirrored")?,
                    rotation: Rotation::from_millidegrees(row.get("rotation")?),
                    position: Point::new(row.get("x")?, row.get("y")?),
                },
            });
            if row.get("locked")? {
                marker.locked.insert((piece, copy));
            }
        }
        let mut query = c.prepare("SELECT * FROM solver_run")?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let marker = markers.get_mut(&row.get("marker")?).ok_or_else(lost)?;
            let seed: String = row.get("seed")?;
            marker.run = Some(SolverRun {
                seed: seed
                    .parse()
                    .map_err(|_| StoreError::Damaged("a seed is not a number".into()))?,
                restarts: row.get("restarts")?,
                moves: row.get::<_, Option<i64>>("moves")?.map(i64::cast_unsigned),
                spent_ms: row.get::<_, i64>("spent_ms")?.cast_unsigned(),
                engine_version: row.get("engine_version")?,
            });
        }
        if !markers.keys().copied().eq(0..markers.len()) {
            return Err(lost());
        }
        project.markers = markers.into_values().collect();
        Ok(())
    }

    /// Marks the project as open or closed. If it is still marked as open
    /// when it is opened, the program ended without closing it.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written.
    pub fn set_in_use(&self, in_use: bool) -> Result<(), StoreError> {
        self.connection
            .execute("UPDATE project SET in_use = ?1", [in_use])?;
        Ok(())
    }

    /// Keeps the current state, so that the user can go back to it. Only the
    /// latest states are kept.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written.
    pub fn add_checkpoint(&mut self, project: &Project) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO history (saved_at, state) VALUES (?1, ?2)",
            params![now(), json(project)?],
        )?;
        transaction.execute(
            "DELETE FROM history WHERE id NOT IN
             (SELECT id FROM history ORDER BY id DESC LIMIT ?1)",
            [HISTORY as i64],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// The states that the user can go back to, the latest one first.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read.
    pub fn checkpoints(&self) -> Result<Vec<Checkpoint>, StoreError> {
        let mut query = self
            .connection
            .prepare("SELECT id, saved_at FROM history ORDER BY id DESC")?;
        let list = query.query_map([], |row| {
            Ok(Checkpoint {
                id: row.get(0)?,
                saved_at: row.get(1)?,
            })
        })?;
        Ok(list.collect::<Result<_, _>>()?)
    }

    /// An earlier state.
    ///
    /// # Errors
    ///
    /// Fails if there is no such state or if it cannot be understood.
    pub fn checkpoint(&self, id: i64) -> Result<Project, StoreError> {
        let query = "SELECT state FROM history WHERE id = ?1";
        let state: String = self.connection.query_row(query, [id], |row| row.get(0))?;
        parse(&state)
    }
}

fn write(t: &Transaction<'_>, project: &Project) -> Result<(), StoreError> {
    // Children before parents.
    for table in [
        "placement",
        "solver_run",
        "marker",
        "cut_plan",
        "order_line",
        "import_note",
        "piece_geometry",
        "piece",
    ] {
        t.execute(&format!("DELETE FROM {table}"), [])?;
    }
    t.execute(
        "INSERT INTO project VALUES (1, ?1, ?2, ?3, ?4, ?5, 0) ON CONFLICT (id) DO UPDATE SET
         name = ?1, spreading = ?2, min_gap = ?3, room = ?4, saved_at = ?5",
        params![
            project.name,
            json(&project.spreading)?,
            project.min_gap.0,
            json(&project.room)?,
            now()
        ],
    )?;
    t.execute(
        "INSERT OR REPLACE INTO fabric VALUES (1, ?1)",
        [json(&project.fabric)?],
    )?;
    t.execute(
        "UPDATE source SET file_name = ?1, unit = ?2, layers = ?3",
        params![
            project.source.file_name,
            json(&project.source.unit)?,
            json(&project.source.layers)?
        ],
    )?;
    for (id, entry) in project.pieces.iter().enumerate() {
        let pattern = &entry.piece.pattern;
        t.execute(
            "INSERT INTO piece VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                pattern.name,
                pattern.size,
                entry.included,
                json(&entry.piece.rules)?,
                json(&(&entry.open, &entry.answered))?
            ],
        )?;
        t.execute(
            "INSERT INTO piece_geometry VALUES (?1, ?2)",
            params![id, json(pattern)?],
        )?;
    }
    let notes = project.notes.iter().map(|n| ("note", json(n)));
    let left_out = project.left_out.iter().map(|l| ("left_out", json(l)));
    for (position, (kind, content)) in notes.chain(left_out).enumerate() {
        t.execute(
            "INSERT INTO import_note VALUES (?1, ?2, ?3)",
            params![position, kind, content?],
        )?;
    }
    for (position, line) in project.order.iter().enumerate() {
        t.execute(
            "INSERT INTO order_line VALUES (?1, ?2, ?3, ?4)",
            params![position, line.size, line.colour, line.quantity],
        )?;
    }
    if let Some(plans) = &project.plans {
        t.execute(
            "INSERT INTO cut_plan VALUES (1, ?1, ?2, ?3)",
            params![plans.chosen, plans.outdated, json(&plans.planned)?],
        )?;
    }
    for (id, marker) in project.markers.iter().enumerate() {
        write_marker(t, id, marker)?;
    }
    Ok(())
}

fn write_marker(t: &Transaction<'_>, id: usize, marker: &LayMarker) -> Result<(), StoreError> {
    t.execute(
        "INSERT INTO marker VALUES (?1, ?2, ?3, ?4)",
        params![
            id,
            json(&marker.ratio)?,
            marker.marker.length.0,
            marker.exported
        ],
    )?;
    let mut insert =
        t.prepare_cached("INSERT INTO placement VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)")?;
    for (position, p) in marker.marker.placements.iter().enumerate() {
        insert.execute(params![
            id,
            position,
            p.piece.0,
            p.copy,
            p.pose.mirrored,
            p.pose.rotation.millidegrees(),
            p.pose.position.x.0,
            p.pose.position.y.0,
            marker.locked.contains(&(p.piece, p.copy)),
        ])?;
    }
    if let Some(run) = &marker.run {
        t.execute(
            "INSERT INTO solver_run VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                // SQLite has no unsigned numbers.
                run.seed.to_string(),
                run.restarts,
                run.moves.map(u64::cast_signed),
                run.spent_ms.cast_signed(),
                run.engine_version
            ],
        )?;
    }
    Ok(())
}

fn json<T: Serialize>(value: &T) -> Result<String, StoreError> {
    Ok(serde_json::to_string(value)?)
}

fn parse<T: DeserializeOwned>(text: &str) -> Result<T, StoreError> {
    Ok(serde_json::from_str(text)?)
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}
