//! Desktop shell of PASTAL: window, commands, events and permissions.

pub mod commands;
pub mod desk;
pub mod error;
pub mod events;
pub mod navigation;
mod smoke;

use std::{path::PathBuf, process::ExitCode};

use tauri::{
    AppHandle, Builder, DragDropEvent, Emitter, Manager, RunEvent, Runtime, WebviewWindowBuilder,
    WindowEvent,
};

use crate::{desk::Desk, events::Event};

/// Starts the application and returns its exit code.
///
/// With `smoke_test` the window stays hidden, the orders of the user are not
/// touched, and the process ends with success as soon as the interface has
/// rendered, or with failure after a timeout.
///
/// # Errors
///
/// Returns an error when the window or the event loop cannot be created.
pub fn run(smoke_test: bool) -> tauri::Result<ExitCode> {
    let app = with_commands(tauri::Builder::default())
        .setup(move |app| {
            let handle = app.handle().clone();
            let desk = Desk::new(&folder(&handle, smoke_test)?, move |event| {
                emit(&handle, &event);
            });
            desk.start_autosave();
            app.manage(desk);

            let config = app
                .config()
                .app
                .windows
                .first()
                .ok_or("no window is configured")?
                .clone();
            let window = WebviewWindowBuilder::from_config(app.handle(), &config)?
                .visible(!smoke_test)
                .on_navigation(|url| navigation::is_allowed(url, cfg!(debug_assertions)))
                .build()?;
            if smoke_test {
                smoke::watch(window);
            }
            Ok(())
        })
        .build(tauri::generate_context!())?;

    let code = app.run_return(|app, event| match event {
        RunEvent::WindowEvent {
            event: WindowEvent::DragDrop(event),
            ..
        } => dropped(&app.state::<Desk>(), event),
        RunEvent::Exit => {
            // Autosave wrote all but the last second.
            if let Err(error) = app.state::<Desk>().close() {
                tracing::error!(code = error.code, "the order could not be closed");
            }
        }
        _ => {}
    });
    Ok(if code == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Adds every command. The browser tests use the same list.
pub fn with_commands<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::list_orders,
            commands::open_order,
            commands::close_order,
            commands::get_order,
            commands::get_drawings,
            commands::save_project,
            commands::list_checkpoints,
            commands::restore_checkpoint,
            commands::import_dxf,
            commands::import_dropped,
            commands::confirm_import,
            commands::rename_order,
            commands::set_unit,
            commands::set_layer,
            commands::answer_question,
            commands::take_answer_back,
            commands::set_included,
            commands::set_rules,
            commands::set_cloth,
            commands::set_quantities,
            commands::set_room,
            commands::plan_cut,
            commands::choose_plan,
            commands::get_marker,
            commands::get_marker_shapes,
            commands::start_nesting,
            commands::cancel_nesting,
            commands::apply_edit,
            commands::probe_placement,
            commands::validate_marker,
            commands::prepare_output,
            commands::get_output_page,
            commands::export_marker,
            commands::get_report,
            commands::export_report,
        ])
}

/// Where the orders are.
fn folder(app: &AppHandle, smoke_test: bool) -> tauri::Result<PathBuf> {
    if smoke_test {
        let name = format!("pastal-smoke-{}", std::process::id());
        return Ok(std::env::temp_dir().join(name));
    }
    Ok(app.path().app_local_data_dir()?.join("orders"))
}

/// The web view never learns the path of a dropped file.
fn dropped(desk: &Desk, event: DragDropEvent) {
    match event {
        DragDropEvent::Enter { .. } => desk.tell(Event::FileHover(true)),
        DragDropEvent::Leave => desk.tell(Event::FileHover(false)),
        DragDropEvent::Drop { paths, .. } => {
            desk.tell(Event::FileHover(false));
            if let Some(path) = paths.into_iter().next() {
                desk.drop_file(path);
            }
        }
        _ => {}
    }
}

fn emit(app: &AppHandle, event: &Event) {
    let sent = event
        .to_message()
        .map_err(tauri::Error::from)
        .and_then(|(name, payload)| app.emit(name, payload));
    if let Err(error) = sent {
        tracing::error!(%error, "an event could not be sent");
    }
}
