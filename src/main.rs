mod address;
#[cfg(unix)]
mod app_bundle;
mod auth;
mod calendar;
mod cli;
mod code;
mod collection;
mod commands;
mod compare;
mod cookies;
mod curl;
mod display;
mod env_file;
mod form;
mod graphql;
#[cfg(feature = "gui")]
mod gui;
mod history;
mod importer;
mod json_path;
mod limited_read;
mod mask;
#[cfg(windows)]
mod own_console;
mod percent;
mod private_file;
mod request;
mod rule;
mod runner;
mod secrets;
mod session;
mod shell_words;
mod store;
mod template;
mod transport;
#[cfg(feature = "gui")]
mod update;
mod workspace;

use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    match commands::run(cli::Cli::read()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) if is_closed_pipe(&error) => ExitCode::SUCCESS,
        Err(error) => {
            // Nothing useful is left to do when stderr itself is closed.
            let _ = writeln!(io::stderr(), "error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

/// `errand-api send x | head` closes our output early, which is not a failure.
fn is_closed_pipe(error: &anyhow::Error) -> bool {
    error.downcast_ref::<io::Error>().is_some_and(|error| error.kind() == io::ErrorKind::BrokenPipe)
}
