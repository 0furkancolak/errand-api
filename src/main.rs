mod address;
mod cli;
mod commands;
mod curl;
mod display;
mod env_file;
mod form;
#[cfg(feature = "gui")]
mod gui;
mod limited_read;
mod mask;
mod private_file;
mod request;
mod shell_words;
mod store;
mod template;
mod transport;
mod workspace;

use std::io::{self, Write};
use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    match commands::run(cli::Cli::parse()) {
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
