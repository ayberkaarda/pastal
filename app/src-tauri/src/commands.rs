//! The commands of the user interface. They only pass calls on.
//!
//! No command takes a path. Files are chosen in dialogs of this process or
//! dropped on the window.

use std::path::PathBuf;

use pastal_project::{
    Edit,
    view::{
        CheckView, CheckpointView, Cloth, LayerUseName, MarkerShapes, MarkerView, OrderCard,
        OrderView, OutputFormat, OutputView, PageImage, PieceAnswer, Quantities, QuestionKind,
        ReportFormat, ReportText, ReportView, Room, RulesView, ShapeView, SheetTexts, UnitName,
        ViolationView,
    },
};
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_dialog::DialogExt;

use crate::{
    desk::{Desk, ImportResult, SavedFile},
    error::CommandError,
};

type Result<T> = std::result::Result<T, CommandError>;
type Shared<'a> = State<'a, Desk>;

/// The orders on this computer, the latest one first.
#[tauri::command(async)]
pub fn list_orders(desk: Shared<'_>) -> Result<Vec<OrderCard>> {
    desk.orders()
}

/// Opens an order.
#[tauri::command(async)]
pub fn open_order(desk: Shared<'_>, id: &str) -> Result<OrderView> {
    desk.open(id)
}

/// Saves and closes the open order.
#[tauri::command(async)]
pub fn close_order(desk: Shared<'_>) -> Result<()> {
    desk.close()
}

/// The open order.
#[tauri::command(async)]
pub fn get_order(desk: Shared<'_>) -> Result<OrderView> {
    desk.change(|_| Ok(()))
}

/// The drawings of all pieces.
#[tauri::command(async)]
pub fn get_drawings(desk: Shared<'_>) -> Result<Vec<ShapeView>> {
    desk.with(|session| Ok(session.drawings()))
}

/// Saves the open order at once.
#[tauri::command(async)]
pub fn save_project(desk: Shared<'_>) -> Result<()> {
    desk.save()
}

/// The states that the user can go back to.
#[tauri::command(async)]
pub fn list_checkpoints(desk: Shared<'_>) -> Result<Vec<CheckpointView>> {
    desk.with(|session| session.checkpoints())
}

/// Goes back to an earlier state.
#[tauri::command(async)]
pub fn restore_checkpoint(desk: Shared<'_>, id: i64) -> Result<OrderView> {
    desk.change(|session| session.restore(id))
}

/// Asks for a pattern file and reads it.
#[tauri::command(async)]
pub fn import_dxf<R: Runtime>(app: AppHandle<R>, desk: Shared<'_>) -> Result<ImportResult> {
    let chosen = app
        .dialog()
        .file()
        .add_filter("DXF", &["dxf"])
        .blocking_pick_file();
    match chosen.and_then(|file| file.into_path().ok()) {
        Some(path) => desk.import(&path),
        None => Ok(ImportResult::Cancelled),
    }
}

/// Reads the file that was dropped on the window.
#[tauri::command(async)]
pub fn import_dropped(desk: Shared<'_>) -> Result<ImportResult> {
    desk.import_dropped()
}

/// Reads the pattern file again with the unit that the user chose.
#[tauri::command(async)]
pub fn confirm_import(desk: Shared<'_>, unit: UnitName) -> Result<ImportResult> {
    desk.confirm_import(unit.into())
}

/// Changes the name of the order.
#[tauri::command(async)]
pub fn rename_order(desk: Shared<'_>, name: &str) -> Result<OrderView> {
    desk.change(|session| session.set_name(name))
}

/// Changes the unit of the pattern file.
#[tauri::command(async)]
pub fn set_unit(desk: Shared<'_>, unit: UnitName) -> Result<OrderView> {
    desk.change(|session| session.set_unit(unit.into()))
}

/// Decides about an unknown layer.
#[tauri::command(async)]
pub fn set_layer(desk: Shared<'_>, name: &str, decision: LayerUseName) -> Result<OrderView> {
    desk.change(|session| session.set_layer(name, decision.into()))
}

/// Answers a question about pieces.
#[tauri::command(async)]
pub fn answer_question(
    desk: Shared<'_>,
    pieces: Vec<u32>,
    question: QuestionKind,
    answer: PieceAnswer,
) -> Result<OrderView> {
    desk.change(|session| session.answer(&pieces, question, answer.try_into()?))
}

/// Opens a question again.
#[tauri::command(async)]
pub fn take_answer_back(
    desk: Shared<'_>,
    pieces: Vec<u32>,
    question: QuestionKind,
) -> Result<OrderView> {
    desk.change(|session| session.take_back(&pieces, question))
}

/// Chooses whether pieces are cut.
#[tauri::command(async)]
pub fn set_included(desk: Shared<'_>, pieces: Vec<u32>, included: bool) -> Result<OrderView> {
    desk.change(|session| session.set_included(&pieces, included))
}

/// Changes how pieces may lie.
#[tauri::command(async)]
pub fn set_rules(desk: Shared<'_>, pieces: Vec<u32>, rules: RulesView) -> Result<OrderView> {
    desk.change(|session| session.set_rules(&pieces, rules))
}

/// Changes the cloth and the spreading.
#[tauri::command(async)]
pub fn set_cloth(desk: Shared<'_>, cloth: Cloth) -> Result<OrderView> {
    desk.change(|session| session.set_cloth(&cloth))
}

/// Changes the ordered quantities.
#[tauri::command(async)]
pub fn set_quantities(desk: Shared<'_>, lines: Vec<Quantities>) -> Result<OrderView> {
    desk.change(|session| session.set_order(&lines))
}

/// Changes what the cutting room can do.
#[tauri::command(async)]
pub fn set_room(desk: Shared<'_>, room: Room) -> Result<OrderView> {
    desk.change(|session| session.set_room(&room))
}

/// Starts planning.
#[tauri::command(async)]
pub fn plan_cut(desk: Shared<'_>) -> Result<()> {
    desk.start_planning()
}

/// Chooses one of the plans.
#[tauri::command(async)]
pub fn choose_plan(desk: Shared<'_>, plan: u32) -> Result<OrderView> {
    desk.change(|session| session.choose_plan(plan))
}

/// A marker.
#[tauri::command(async)]
pub fn get_marker(desk: Shared<'_>, marker: u32) -> Result<MarkerView> {
    desk.with(|session| session.marker(marker))
}

/// The shapes on a marker.
#[tauri::command(async)]
pub fn get_marker_shapes(desk: Shared<'_>, marker: u32) -> Result<MarkerShapes> {
    desk.with(|session| session.shapes(marker))
}

/// Starts a search for a shorter marker.
#[tauri::command(async)]
pub fn start_nesting(desk: Shared<'_>, marker: u32, seconds: u32) -> Result<()> {
    desk.start_nesting(marker, seconds)
}

/// Stops the running search or planning. A search keeps its best marker.
#[tauri::command(async)]
pub fn cancel_nesting(desk: Shared<'_>) {
    desk.cancel();
}

/// Changes a marker by hand.
#[tauri::command(async)]
pub fn apply_edit(desk: Shared<'_>, marker: u32, edit: Edit) -> Result<MarkerView> {
    desk.with(|session| session.edit(marker, &edit))
}

/// What would be wrong if a piece lay somewhere else.
#[tauri::command(async)]
pub fn probe_placement(
    desk: Shared<'_>,
    marker: u32,
    placement: u32,
    x: f64,
    y: f64,
    degrees: f64,
) -> Result<Vec<ViolationView>> {
    desk.with(|session| session.probe(marker, placement, x, y, degrees))
}

/// Checks a marker from the beginning and measures it.
#[tauri::command(async)]
pub fn validate_marker(desk: Shared<'_>, marker: u32) -> Result<CheckView> {
    desk.with(|session| session.check(marker))
}

/// Makes the file of a marker for a printer or plotter.
#[tauri::command(async)]
pub fn prepare_output(
    desk: Shared<'_>,
    marker: u32,
    format: OutputFormat,
    texts: SheetTexts,
) -> Result<OutputView> {
    desk.prepare_output(marker, format, texts)
}

/// Draws a page of the prepared file.
#[tauri::command(async)]
pub fn get_output_page(desk: Shared<'_>, page: u32, scale: f32) -> Result<PageImage> {
    desk.output_page(page, scale)
}

/// Asks for a place and saves the prepared file. Returns nothing if the user
/// changed their mind.
#[tauri::command(async)]
pub fn export_marker<R: Runtime>(
    app: AppHandle<R>,
    desk: Shared<'_>,
    name: &str,
) -> Result<Option<SavedFile>> {
    let extension = desk.output_extension()?;
    let path = ask_where(&app, name, extension);
    path.map(|path| desk.save_output(&path)).transpose()
}

/// The cloth report of the chosen plan.
#[tauri::command(async)]
pub fn get_report(desk: Shared<'_>) -> Result<ReportView> {
    desk.with(|session| session.report())
}

/// Asks for a place and saves the report.
#[tauri::command(async)]
pub fn export_report<R: Runtime>(
    app: AppHandle<R>,
    desk: Shared<'_>,
    name: &str,
    report: ReportText,
    format: ReportFormat,
) -> Result<Option<SavedFile>> {
    let extension = match format {
        ReportFormat::Pdf => "pdf",
        ReportFormat::Csv => "csv",
    };
    let path = ask_where(&app, name, extension);
    path.map(|path| desk.save_report(&path, report, format))
        .transpose()
}

/// Only a dialog of this process decides about the folder.
fn ask_where<R: Runtime>(app: &AppHandle<R>, name: &str, extension: &str) -> Option<PathBuf> {
    let chosen = app
        .dialog()
        .file()
        .set_file_name(suggested_name(name, extension))
        .add_filter(extension.to_uppercase(), &[extension])
        .blocking_save_file();
    chosen.and_then(|file| file.into_path().ok())
}

/// A file name without characters that Windows does not accept.
fn suggested_name(name: &str, extension: &str) -> String {
    let allowed = |c: char| {
        if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
            '-'
        } else {
            c
        }
    };
    let name: String = name.chars().take(100).map(allowed).collect();
    let name = name.trim_matches([' ', '.']);
    let name = if name.is_empty() { "pastal" } else { name };
    format!("{name}.{extension}")
}

#[cfg(test)]
mod tests {
    use super::suggested_name;

    #[test]
    fn suggested_names_are_accepted_by_windows() {
        assert_eq!(suggested_name("GM-214: M1/L2", "pdf"), "GM-214- M1-L2.pdf");
        assert_eq!(suggested_name("..\\..", "csv"), "-.csv");
        assert_eq!(suggested_name(" . ", "csv"), "pastal.csv");
    }
}
