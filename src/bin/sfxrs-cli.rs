//! Standalone console entry point for headless use on every platform.
use std::process::ExitCode;

fn main() -> ExitCode {
    sfxrs::cli::run(std::env::args_os().skip(1))
}
