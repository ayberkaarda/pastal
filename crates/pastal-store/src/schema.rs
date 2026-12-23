//! Tables and the steps from one version to the next.

/// Every entry brings a file from version `index` to `index + 1`. Entries are
/// never changed after a release, only added.
pub(crate) const MIGRATIONS: &[&str] = &["
CREATE TABLE project (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    name TEXT NOT NULL,
    spreading TEXT NOT NULL,
    min_gap INTEGER NOT NULL,
    room TEXT NOT NULL,
    saved_at INTEGER NOT NULL,
    in_use INTEGER NOT NULL
) STRICT;
CREATE TABLE source (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    file_name TEXT NOT NULL,
    unit TEXT NOT NULL,
    layers TEXT NOT NULL,
    content BLOB NOT NULL
) STRICT;
CREATE TABLE piece (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    size TEXT,
    included INTEGER NOT NULL,
    rules TEXT NOT NULL,
    decisions TEXT NOT NULL
) STRICT;
CREATE TABLE piece_geometry (
    piece INTEGER PRIMARY KEY REFERENCES piece (id),
    pattern TEXT NOT NULL
) STRICT;
CREATE TABLE import_note (
    position INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('note', 'left_out')),
    content TEXT NOT NULL
) STRICT;
CREATE TABLE fabric (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    definition TEXT NOT NULL
) STRICT;
CREATE TABLE order_line (
    position INTEGER PRIMARY KEY,
    size TEXT NOT NULL,
    colour TEXT NOT NULL,
    quantity INTEGER NOT NULL
) STRICT;
CREATE TABLE cut_plan (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    chosen INTEGER NOT NULL,
    outdated INTEGER NOT NULL,
    planned TEXT NOT NULL
) STRICT;
CREATE TABLE marker (
    id INTEGER PRIMARY KEY,
    ratio TEXT NOT NULL,
    length INTEGER NOT NULL,
    exported INTEGER NOT NULL
) STRICT;
CREATE TABLE placement (
    marker INTEGER NOT NULL REFERENCES marker (id),
    position INTEGER NOT NULL,
    piece INTEGER NOT NULL REFERENCES piece (id),
    copy INTEGER NOT NULL,
    mirrored INTEGER NOT NULL,
    rotation INTEGER NOT NULL,
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    locked INTEGER NOT NULL,
    PRIMARY KEY (marker, position)
) STRICT, WITHOUT ROWID;
CREATE TABLE solver_run (
    marker INTEGER PRIMARY KEY REFERENCES marker (id),
    seed TEXT NOT NULL,
    restarts INTEGER NOT NULL,
    moves INTEGER,
    spent_ms INTEGER NOT NULL,
    engine_version TEXT NOT NULL
) STRICT;
CREATE TABLE history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    saved_at INTEGER NOT NULL,
    state TEXT NOT NULL
) STRICT;
"];
