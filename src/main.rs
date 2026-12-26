//! Binary entry point for the desktop application and command-line interface.
#![cfg_attr(
    all(not(debug_assertions), feature = "gui"),
    windows_subsystem = "windows"
)]
use std::process::ExitCode;

#[cfg(feature = "gui")]
fn main() -> ExitCode {
    if std::env::args_os().len() > 1 {
        sfxrs::cli::run(std::env::args_os().skip(1))
    } else {
        match sfxrs::ui::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("sfxrs: {error}");
                ExitCode::FAILURE
            }
        }
    }
}

#[cfg(not(feature = "gui"))]
fn main() -> ExitCode {
    sfxrs::cli::run(std::env::args_os().skip(1))
}
