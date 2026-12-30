// Purpose: Desktop application binary entrypoint, and the command line when opened as `modus`.

// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    // Before anything of the app starts, so no window or Dock icon appears.
    if let Some(args) = modus_lib::cli::arguments(std::env::args_os()) {
        return modus_lib::cli::run(args);
    }
    modus_lib::run();
    std::process::ExitCode::SUCCESS
}
