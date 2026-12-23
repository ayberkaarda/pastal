//! What the commands do, without the window system, so that it can be tested.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use pastal_io::dxf::MAX_BYTES;
use pastal_model::Unit;
use pastal_project::{
    Created, Library, Printed, ProjectError, Session, report_file,
    view::{
        OrderCard, OrderView, OutputFormat, OutputView, PageImage, ReportFormat, ReportText,
        SearchPreview, SheetTexts, UnitQuestionView,
    },
};
use serde::Serialize;
use ts_rs::TS;

use crate::{
    error::CommandError,
    events::{
        DroppedFile, Event, PlanFinished, PlanProgress, Saved, SearchFinished, SearchProgress,
    },
};

/// How often a running search reports.
const TICK: Duration = Duration::from_millis(200);
/// Longest time between a change and its autosave.
const AUTOSAVE: Duration = Duration::from_millis(1_000);

type Listener = Arc<dyn Fn(Event) + Send + Sync>;
type Result<T> = std::result::Result<T, CommandError>;

/// The result of choosing a pattern file.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum ImportResult {
    /// No file was chosen.
    Cancelled,
    /// The unit has to be decided first, with `confirm_import`.
    UnitNeeded {
        /// The file.
        file_name: String,
        /// The question.
        question: UnitQuestionView,
    },
    /// The new order, which is open now.
    Order {
        /// The order.
        order: Box<OrderView>,
    },
}

/// A file that was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SavedFile {
    /// Its name, without the folder.
    pub file_name: String,
}

/// A pattern file that waits for a decision.
struct Pending {
    file_name: String,
    content: Vec<u8>,
}

/// The state behind all commands.
#[derive(Clone)]
pub struct Desk {
    shared: Arc<Shared>,
}

struct Shared {
    library: Result<Library>,
    session: Mutex<Option<Session>>,
    pending: Mutex<Option<Pending>>,
    dropped: Mutex<Option<PathBuf>>,
    /// The file that the user looks at before saving it.
    printed: Mutex<Option<Printed>>,
    /// Stops the running job. There is at most one.
    job: Mutex<Option<Arc<AtomicBool>>>,
    listener: Listener,
}

/// A panic in one command must not block all later ones.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failure(code: &str) -> CommandError {
    CommandError {
        code: code.to_owned(),
        message_key: format!("error_{code}"),
        details: std::collections::BTreeMap::new(),
    }
}

impl Desk {
    /// Opens the folder of the orders. If that fails, every command returns
    /// the reason, so that the window can show it.
    pub fn new(folder: &Path, listener: impl Fn(Event) + Send + Sync + 'static) -> Self {
        Self {
            shared: Arc::new(Shared {
                library: Library::open(folder).map_err(CommandError::from),
                session: Mutex::default(),
                pending: Mutex::default(),
                dropped: Mutex::default(),
                printed: Mutex::default(),
                job: Mutex::default(),
                listener: Arc::new(listener),
            }),
        }
    }

    fn library(&self) -> Result<&Library> {
        self.shared.library.as_ref().map_err(Clone::clone)
    }

    /// Works with the open order.
    ///
    /// # Errors
    ///
    /// Fails if no order is open or if the work fails.
    pub fn with<T>(
        &self,
        work: impl FnOnce(&mut Session) -> std::result::Result<T, ProjectError>,
    ) -> Result<T> {
        let mut session = lock(&self.shared.session);
        let session = session.as_mut().ok_or_else(|| failure("no_order"))?;
        Ok(work(session)?)
    }

    /// Changes the open order and returns it.
    ///
    /// # Errors
    ///
    /// Fails if no order is open or if the change fails.
    pub fn change(
        &self,
        work: impl FnOnce(&mut Session) -> std::result::Result<(), ProjectError>,
    ) -> Result<OrderView> {
        self.with(|session| {
            work(session)?;
            session.view()
        })
    }

    /// The list on the first screen.
    ///
    /// # Errors
    ///
    /// Fails if the folder cannot be read.
    pub fn orders(&self) -> Result<Vec<OrderCard>> {
        Ok(self.library()?.orders()?)
    }

    /// Opens an order and closes the one that was open.
    ///
    /// # Errors
    ///
    /// Fails if the order cannot be opened.
    pub fn open(&self, id: &str) -> Result<OrderView> {
        self.close()?;
        let mut session = self.library()?.session(id)?;
        let view = session.view()?;
        *lock(&self.shared.session) = Some(session);
        Ok(view)
    }

    /// Saves and closes the open order.
    ///
    /// # Errors
    ///
    /// Fails if the order cannot be saved. It then stays open.
    pub fn close(&self) -> Result<()> {
        self.cancel();
        let mut open = lock(&self.shared.session);
        if let Some(session) = open.as_mut() {
            session.save()?;
        }
        if let Some(session) = open.take() {
            session.close()?;
        }
        *lock(&self.shared.printed) = None;
        Ok(())
    }

    /// Reads a pattern file from a path that the user chose in this process.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read as a pattern.
    pub fn import(&self, path: &Path) -> Result<ImportResult> {
        let size = path.metadata().map_err(ProjectError::from)?.len();
        if size > MAX_BYTES as u64 {
            return Err(failure("import_too_large"));
        }
        let content = fs::read(path).map_err(ProjectError::from)?;
        self.create(
            Pending {
                file_name: file_name(path),
                content,
            },
            None,
        )
    }

    /// Reads the file that waits for its unit.
    ///
    /// # Errors
    ///
    /// Fails if there is no such file.
    pub fn confirm_import(&self, unit: Unit) -> Result<ImportResult> {
        let pending = lock(&self.shared.pending).take();
        self.create(pending.ok_or_else(|| failure("unknown_item"))?, Some(unit))
    }

    fn create(&self, file: Pending, unit: Option<Unit>) -> Result<ImportResult> {
        let created = self
            .library()?
            .create(&file.file_name, file.content.clone(), unit)?;
        match created {
            Created::Order(mut session) => {
                self.close()?;
                let order = Box::new(session.view()?);
                *lock(&self.shared.session) = Some(*session);
                Ok(ImportResult::Order { order })
            }
            Created::UnitNeeded(question) => {
                let file_name = file.file_name.clone();
                *lock(&self.shared.pending) = Some(file);
                Ok(ImportResult::UnitNeeded {
                    file_name,
                    question,
                })
            }
        }
    }

    /// Remembers a file that was dropped on the window.
    pub fn drop_file(&self, path: PathBuf) {
        let file_name = file_name(&path);
        *lock(&self.shared.dropped) = Some(path);
        self.tell(Event::FileDropped(DroppedFile { file_name }));
    }

    /// Reads the file that was dropped on the window.
    ///
    /// # Errors
    ///
    /// Fails if no file was dropped or if it cannot be read.
    pub fn import_dropped(&self) -> Result<ImportResult> {
        let path = lock(&self.shared.dropped).take();
        self.import(&path.ok_or_else(|| failure("unknown_item"))?)
    }

    /// Passes an event on.
    pub fn tell(&self, event: Event) {
        (self.shared.listener)(event);
    }

    // Files for printers and plotters

    /// Makes the file of a marker and keeps it, so that the user can look at
    /// it before saving.
    ///
    /// # Errors
    ///
    /// Fails if the marker is not valid or if a setting is out of range.
    pub fn prepare_output(
        &self,
        marker: u32,
        format: OutputFormat,
        texts: SheetTexts,
    ) -> Result<OutputView> {
        // The order stays usable while the file is made.
        let (valid, drawing) = self.with(|session| session.drawing(marker))?;
        let printed = Printed::new(marker, valid, &drawing, format, texts)?;
        let view = printed.view().clone();
        *lock(&self.shared.printed) = Some(printed);
        Ok(view)
    }

    fn printed(&self) -> Result<Printed> {
        let printed = lock(&self.shared.printed).clone();
        printed.ok_or_else(|| failure("unknown_item"))
    }

    /// Draws a page of the prepared file.
    ///
    /// # Errors
    ///
    /// Fails if there is no such page.
    pub fn output_page(&self, page: u32, scale: f32) -> Result<PageImage> {
        let picture = self.printed()?.page(page, scale)?;
        let png = picture.png().map_err(ProjectError::from)?;
        Ok(PageImage {
            width: picture.width,
            height: picture.height,
            png: BASE64_STANDARD.encode(png),
        })
    }

    /// The ending of the prepared file, for the dialog. Fails before the user
    /// has to choose a name for nothing.
    ///
    /// # Errors
    ///
    /// Fails if the marker was changed since.
    pub fn output_extension(&self) -> Result<&'static str> {
        let printed = self.printed()?;
        self.with(|session| session.check_printed(&printed))?;
        Ok(printed.extension())
    }

    /// Saves the prepared file.
    ///
    /// # Errors
    ///
    /// Fails if the marker was changed since, or if the file cannot be written.
    pub fn save_output(&self, path: &Path) -> Result<SavedFile> {
        let printed = self.printed()?;
        self.with(|session| {
            session.check_printed(&printed)?;
            write(path, printed.content())?;
            session.accept_printed(&printed)
        })?;
        Ok(SavedFile {
            file_name: file_name(path),
        })
    }

    /// Saves the report. The plan has to be valid.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written.
    pub fn save_report(
        &self,
        path: &Path,
        report: ReportText,
        format: ReportFormat,
    ) -> Result<SavedFile> {
        self.with(|session| session.report().map(|_| ()))?;
        write(path, &report_file(report, format)?)?;
        Ok(SavedFile {
            file_name: file_name(path),
        })
    }

    // Jobs

    /// Starts planning. The result comes as an event.
    ///
    /// # Errors
    ///
    /// Fails if another job is running or if decisions are missing.
    pub fn start_planning(&self) -> Result<()> {
        let cancel = self.begin()?;
        let job = match self.with(|session| session.plan_job(threads())) {
            Ok(job) => job,
            Err(error) => {
                self.end();
                return Err(error);
            }
        };
        let desk = self.clone();
        thread::spawn(move || {
            let result = job.run(&cancel, &|tried| {
                desk.tell(Event::PlanProgress(PlanProgress {
                    tried: u32::try_from(tried).unwrap_or(u32::MAX),
                }));
            });
            let result = result.map_err(CommandError::from);
            let result = result.and_then(|plans| desk.change(|s| s.accept_plan(plans)));
            desk.end();
            let (order, error) = split(result);
            desk.tell(Event::PlanFinished(Box::new(PlanFinished { order, error })));
        });
        Ok(())
    }

    /// Starts a search for a shorter marker. The result comes as an event.
    ///
    /// # Errors
    ///
    /// Fails if another job is running or if there is no such marker.
    pub fn start_nesting(&self, marker: u32, seconds: u32) -> Result<()> {
        let cancel = self.begin()?;
        let job = match self.with(|session| session.search_job(marker, seconds, threads())) {
            Ok(job) => job,
            Err(error) => {
                self.end();
                return Err(error);
            }
        };
        let latest: Arc<Mutex<Option<SearchPreview>>> = Arc::default();
        let done = Arc::new(AtomicBool::new(false));
        let reporter = {
            let (desk, latest, done) = (self.clone(), Arc::clone(&latest), Arc::clone(&done));
            let start = Instant::now();
            thread::spawn(move || {
                while !done.load(Ordering::Relaxed) {
                    thread::park_timeout(TICK);
                    if let Some(preview) = lock(&latest).take() {
                        desk.tell(Event::SearchImproved(preview));
                    }
                    desk.tell(Event::SearchProgress(SearchProgress {
                        marker,
                        elapsed: start.elapsed().as_secs_f64(),
                        seconds,
                    }));
                }
            })
        };
        let desk = self.clone();
        thread::spawn(move || {
            let result = job.run(&cancel, &|found| {
                *lock(&latest) = Some(job.preview(found));
            });
            done.store(true, Ordering::Relaxed);
            reporter.thread().unpark();
            if reporter.join().is_err() {
                tracing::error!("the reporter of a search failed");
            }
            let result = result.map_err(CommandError::from);
            let result = result.and_then(|found| desk.with(|s| s.accept_search(found)));
            desk.end();
            let (marker, error) = split(result);
            desk.tell(Event::SearchFinished(Box::new(SearchFinished {
                marker,
                error,
            })));
        });
        Ok(())
    }

    /// Stops the running job, if there is one.
    pub fn cancel(&self) {
        if let Some(cancel) = lock(&self.shared.job).as_ref() {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    fn begin(&self) -> Result<Arc<AtomicBool>> {
        let mut job = lock(&self.shared.job);
        if job.is_some() {
            return Err(failure("job_running"));
        }
        Ok(Arc::clone(job.insert(Arc::default())))
    }

    fn end(&self) {
        *lock(&self.shared.job) = None;
    }

    // Saving

    /// Saves the open order if it was changed.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written.
    pub fn save(&self) -> Result<()> {
        let mut session = lock(&self.shared.session);
        let Some(session) = session.as_mut().filter(|s| s.is_dirty()) else {
            return Ok(());
        };
        let result = session.save().map_err(CommandError::from);
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        self.tell(Event::Saved(Saved {
            at: since.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0)),
            error: result.clone().err(),
        }));
        result
    }

    /// Saves changes in the background as long as the program runs.
    pub fn start_autosave(&self) {
        let desk = self.clone();
        thread::spawn(move || {
            loop {
                thread::sleep(AUTOSAVE);
                // The event tells the user; the next round tries again.
                let _ = desk.save();
            }
        });
    }
}

/// Writes a file so that an earlier one with this name is either kept or
/// replaced completely.
fn write(path: &Path, content: &[u8]) -> std::result::Result<(), ProjectError> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = path.with_file_name(name);
    let written = fs::write(&temporary, content).and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        // The first error is the interesting one.
        let _ = fs::remove_file(&temporary);
    }
    Ok(written?)
}

fn split<T>(result: Result<T>) -> (Option<T>, Option<CommandError>) {
    match result {
        Ok(value) => (Some(value), None),
        Err(error) => (None, Some(error)),
    }
}

/// One search per processor thread, but one thread stays free for the window.
fn threads() -> u32 {
    let threads = thread::available_parallelism().map_or(1, usize::from);
    u32::try_from(threads.saturating_sub(1).max(1)).unwrap_or(1)
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}
