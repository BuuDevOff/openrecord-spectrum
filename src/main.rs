//! The program OpenRecord starts: see the library for what it does.

use std::io;
use std::process::ExitCode;

use openrecord_plugin_kit::sdk::SdkError;

fn main() -> ExitCode {
    match or_spectrum::session::run(io::stdin().lock(), io::stdout().lock()) {
        Ok(()) | Err(SdkError::Shutdown) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
