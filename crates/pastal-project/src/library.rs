//! The folder with all orders.

use std::{
    fs::{self, File, TryLockError},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use pastal_model::{Project, Source, Unit};
use pastal_store::Store;

use crate::{
    ProjectError, Session,
    import::{Reading, read_patterns},
    session,
    view::{OrderCard, UnitQuestionView},
};

const EXTENSION: &str = "pastal";

/// All orders on this computer. Only one program can use them at a time.
#[derive(Debug)]
pub struct Library {
    folder: PathBuf,
    /// Holds the lock until the program ends, also if it crashes.
    _lock: File,
}

/// What happened when a pattern file was opened.
#[derive(Debug)]
pub enum Created {
    /// The new order.
    Order(Box<Session>),
    /// The unit has to be decided first. Nothing was saved.
    UnitNeeded(UnitQuestionView),
}

impl Library {
    /// Opens the folder and creates it if necessary.
    ///
    /// # Errors
    ///
    /// Fails if the folder cannot be used, or if another program uses it.
    pub fn open(folder: &Path) -> Result<Self, ProjectError> {
        fs::create_dir_all(folder)?;
        let lock = File::create(folder.join("lock"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(ProjectError::AlreadyOpen),
            Err(TryLockError::Error(error)) => return Err(error.into()),
        }
        Ok(Self {
            folder: folder.to_owned(),
            _lock: lock,
        })
    }

    /// The orders, the latest one first. Files that cannot be used are listed
    /// with their problem.
    ///
    /// # Errors
    ///
    /// Fails if the folder cannot be read.
    pub fn orders(&self) -> Result<Vec<OrderCard>, ProjectError> {
        let mut cards = Vec::new();
        for entry in fs::read_dir(&self.folder)? {
            let path = entry?.path();
            if path.extension().is_none_or(|e| e != EXTENSION) {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let card = Store::open(&path)
                .and_then(|store| store.overview())
                .map_or_else(
                    |error| broken(id, &path, &ProjectError::from(error)),
                    |overview| session::card(id, overview),
                );
            cards.push(card);
        }
        cards.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then_with(|| b.id.cmp(&a.id)));
        Ok(cards)
    }

    /// Reads a pattern file and makes a new order from it. `unit` is the
    /// answer to an earlier question.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or the order cannot be saved.
    pub fn create(
        &self,
        file_name: &str,
        content: Vec<u8>,
        unit: Option<Unit>,
    ) -> Result<Created, ProjectError> {
        let source = Source {
            file_name: file_name.to_owned(),
            unit,
            layers: Vec::new(),
        };
        let patterns = match read_patterns(&content, source, &[])? {
            Reading::Done(patterns) => *patterns,
            Reading::UnitNeeded(question) => return Ok(Created::UnitNeeded(question.into())),
        };
        let from_file = Path::new(file_name).file_stem().and_then(|s| s.to_str());
        let name = patterns.style.clone();
        let name = name.or_else(|| from_file.map(str::to_owned));
        let mut project = Project::new(name.unwrap_or_default());
        session::take_patterns(&mut project, patterns);

        // Two orders may be made within the same millisecond.
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let mut number = since.map_or(0, |d| d.as_millis());
        while self.path(&number.to_string())?.exists() {
            number += 1;
        }
        let id = number.to_string();
        let store = Store::create(&self.path(&id)?, &project, &content)?;
        store.set_in_use(true)?;
        Ok(Created::Order(Box::new(Session::new(
            id, project, content, store,
        ))))
    }

    /// Opens an order.
    ///
    /// # Errors
    ///
    /// Fails if there is no such order or if its file cannot be used.
    pub fn session(&self, id: &str) -> Result<Session, ProjectError> {
        let path = self.path(id)?;
        if !path.exists() {
            return Err(ProjectError::Unknown);
        }
        let store = Store::open(&path)?;
        let project = store.load()?;
        let content = store.source()?;
        store.set_in_use(true)?;
        Ok(Session::new(id.to_owned(), project, content, store))
    }

    /// Only digits, so that an identifier can never lead to another folder.
    fn path(&self, id: &str) -> Result<PathBuf, ProjectError> {
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ProjectError::Unknown);
        }
        Ok(self.folder.join(id).with_extension(EXTENSION))
    }
}

fn broken(id: &str, path: &Path, error: &ProjectError) -> OrderCard {
    let modified = path.metadata().and_then(|m| m.modified()).ok();
    let since = modified.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    OrderCard {
        id: id.to_owned(),
        name: String::new(),
        file_name: String::new(),
        garments: 0,
        stage: None,
        open_questions: 0,
        violations: 0,
        placed: 0,
        exported: false,
        saved_at: since.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0)),
        interrupted: false,
        problem: Some(error.code().to_owned()),
    }
}
