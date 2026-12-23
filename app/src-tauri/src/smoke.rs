//! Start-up check that needs no visible window.

use std::{
    thread,
    time::{Duration, Instant},
};

use tauri::{Manager, WebviewWindow};

const TIMEOUT: Duration = Duration::from_secs(20);
const INTERVAL: Duration = Duration::from_millis(100);
const HEADING: &str = "document.querySelector('h1')?.textContent ?? ''";

/// Ends the process with 0 once the interface shows its heading, else with 1.
pub fn watch(window: WebviewWindow) {
    thread::spawn(move || {
        let started = Instant::now();
        while started.elapsed() < TIMEOUT {
            thread::sleep(INTERVAL);
            let app = window.clone();
            let request = window.eval_with_callback(HEADING, move |heading| {
                if heading.contains("PASTAL") {
                    println!("smoke test: interface rendered");
                    app.app_handle().exit(0);
                }
            });
            if let Err(error) = request {
                eprintln!("smoke test: {error}");
                break;
            }
        }
        eprintln!("smoke test: the interface did not render");
        window.app_handle().exit(1);
    });
}
