mod blueprint;
mod cli;
mod config;
mod scripts;
mod snapshot;
mod validate;

use std::process::ExitCode;

/// Runs the FiatLux cli
///
/// Returns an exit code instead of calling [`std::process::exit`] directly so
/// buffered output is flushed and destructors run before the process exits.
pub fn run() -> ExitCode {
    match cli::match_command() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e:?}");
            ExitCode::FAILURE
        }
    }
}
