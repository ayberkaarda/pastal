//! Desktop shell of PASTAL: window, commands, events and permissions.

pub mod error;
pub mod navigation;
mod smoke;

use std::process::ExitCode;

use tauri::WebviewWindowBuilder;

/// Starts the application and returns its exit code.
///
/// With `smoke_test` the window stays hidden, and the process ends with success
/// as soon as the interface has rendered, or with failure after a timeout.
///
/// # Errors
///
/// Returns an error when the window or the event loop cannot be created.
pub fn run(smoke_test: bool) -> tauri::Result<ExitCode> {
    let app = tauri::Builder::default()
        .setup(move |app| {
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

    let code = app.run_return(|_, _| {});
    Ok(if code == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
