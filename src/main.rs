#![cfg_attr(not(test), windows_subsystem = "windows")]

mod app;
mod error;
mod hook;
mod log;
mod remap;
mod state;
mod tray;
mod win32;

fn main() {
    if let Err(error) = app::run() {
        log::internal(&format!("fatal startup/runtime error: {error}"));
        win32::show_error_dialog(&error.to_string());
    }
}
