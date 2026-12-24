use std::path::PathBuf;
use std::time::Duration;

use clap::{Args, Parser, Subcommand};

use crate::request::Method;
use crate::transport::{Limits, Redirects};

const DEFAULT_TIMEOUT_SECONDS: u64 = 30;
const MAX_TIMEOUT_SECONDS: u64 = 3600;
const DEFAULT_MAX_RESPONSE_BYTES: u64 = 10 * 1024 * 1024;
const LARGEST_MAX_RESPONSE_BYTES: u64 = 1024 * 1024 * 1024;

/// Save HTTP requests by name and send them later.
#[derive(Parser)]
#[command(version)]
pub struct Cli {
    /// Folder with the saved requests [env: ERRAND_API_DIR] [default: ~/.config/errand-api]
    #[arg(long, global = true, value_name = "FOLDER")]
    pub dir: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Save a request under a name
    Save(SaveArgs),
    /// Change parts of a saved request
    Edit(EditArgs),
    /// List the saved requests
    List,
    /// Send a saved request and print the response
    Send(SendArgs),
    /// Delete a saved request
    Delete { name: String },
    /// Save a curl command as a request
    Import(ImportArgs),
    /// Print a saved request as a curl command
    Export { name: String },
    /// Open the window
    Gui(SendOptions),
}

#[derive(Args)]
pub struct SaveArgs {
    pub name: String,

    /// Address, may contain variables such as {{base_url}}
    pub url: String,

    #[command(flatten)]
    pub parts: RequestParts,

    /// Replace a saved request that has the same name
    #[arg(long)]
    pub force: bool,
}

#[derive(Args)]
pub struct EditArgs {
    pub name: String,

    /// New name
    #[arg(long, value_name = "NAME")]
    pub rename: Option<String>,

    /// New address
    #[arg(long)]
    pub url: Option<String>,

    #[command(flatten)]
    pub parts: RequestParts,

    /// Remove every header with this name, can be repeated
    #[arg(long, value_name = "NAME")]
    pub remove_header: Vec<String>,

    /// Remove the body or the form
    #[arg(long, conflicts_with_all = ["body", "body_file", "form"])]
    pub no_body: bool,
}

/// What `save` sets and `edit` replaces.
#[derive(Args)]
pub struct RequestParts {
    /// HTTP method; a new request uses GET, or POST when it has a body or a form
    #[arg(short = 'X', long, value_enum, ignore_case = true)]
    pub method: Option<Method>,

    /// Header as "Name: value", can be repeated; `edit` replaces headers of the same name
    #[arg(short = 'H', long = "header", value_name = "HEADER")]
    pub headers: Vec<String>,

    /// Request body, saved exactly as written
    #[arg(short = 'd', long, allow_hyphen_values = true, conflicts_with_all = ["body_file", "form"])]
    pub body: Option<String>,

    /// Read the request body from a file, or from standard input with "-"
    #[arg(long, value_name = "FILE", conflicts_with = "form")]
    pub body_file: Option<PathBuf>,

    /// Form field as "name=text" or "name=@file", can be repeated
    #[arg(short = 'F', long, value_name = "FIELD")]
    pub form: Vec<String>,
}

#[derive(Args)]
pub struct ImportArgs {
    pub name: String,

    /// The command in quotes; read from standard input when left out
    #[arg(value_name = "CURL")]
    pub command: Option<String>,

    /// Replace a saved request that has the same name
    #[arg(long)]
    pub force: bool,
}

#[derive(Args)]
pub struct SendArgs {
    pub name: String,

    #[command(flatten)]
    pub options: SendOptions,
}

#[derive(Args)]
pub struct SendOptions {
    /// File with NAME=value lines [default: default.env in the request folder, if it exists]
    #[arg(short, long, value_name = "FILE")]
    pub env: Option<PathBuf>,

    /// Follow redirects; secret headers are not sent to another server
    #[arg(short = 'L', long)]
    pub follow: bool,

    /// Seconds allowed for the whole exchange
    #[arg(long, value_name = "SECONDS", default_value_t = DEFAULT_TIMEOUT_SECONDS,
          value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECONDS))]
    pub timeout: u64,

    /// Largest accepted response body, also after it is unpacked
    #[arg(long, value_name = "BYTES", default_value_t = DEFAULT_MAX_RESPONSE_BYTES,
          value_parser = clap::value_parser!(u64).range(1..=LARGEST_MAX_RESPONSE_BYTES))]
    pub max_size: u64,
}

impl SendOptions {
    pub fn limits(&self) -> Limits {
        Limits { timeout: Duration::from_secs(self.timeout), max_response_bytes: self.max_size }
    }

    pub fn redirects(&self) -> Redirects {
        if self.follow { Redirects::Follow } else { Redirects::Show }
    }
}
