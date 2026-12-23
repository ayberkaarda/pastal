//! PASTAL desktop application.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    let smoke_test = std::env::args().skip(1).any(|arg| arg == "--smoke-test");
    match pastal_app::run(smoke_test) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("PASTAL could not start: {error}");
            ExitCode::FAILURE
        }
    }
}
