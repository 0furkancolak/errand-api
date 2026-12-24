use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

use crate::request::Method;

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
    /// List the saved requests
    List,
    /// Send a saved request and print the response
    Send(SendArgs),
    /// Delete a saved request
    Delete { name: String },
}

#[derive(Args)]
pub struct SaveArgs {
    pub name: String,

    /// Address, may contain variables such as {{base_url}}
    pub url: String,

    /// HTTP method [default: GET, or POST when there is a body]
    #[arg(short = 'X', long, value_enum, ignore_case = true)]
    pub method: Option<Method>,

    /// Header as "Name: value", can be repeated
    #[arg(short = 'H', long = "header", value_name = "HEADER")]
    pub headers: Vec<String>,

    /// Request body, saved exactly as written
    #[arg(short = 'd', long, allow_hyphen_values = true, conflicts_with = "body_file")]
    pub body: Option<String>,

    /// Read the request body from a file, or from standard input with "-"
    #[arg(long, value_name = "FILE")]
    pub body_file: Option<PathBuf>,

    /// Replace a saved request that has the same name
    #[arg(long)]
    pub force: bool,
}

#[derive(Args)]
pub struct SendArgs {
    pub name: String,

    /// File with NAME=value lines [default: default.env in the request folder, if it exists]
    #[arg(short, long, value_name = "FILE")]
    pub env: Option<PathBuf>,

    /// Seconds allowed for the whole exchange
    #[arg(long, value_name = "SECONDS", default_value_t = DEFAULT_TIMEOUT_SECONDS,
          value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECONDS))]
    pub timeout: u64,

    /// Largest accepted response body
    #[arg(long, value_name = "BYTES", default_value_t = DEFAULT_MAX_RESPONSE_BYTES,
          value_parser = clap::value_parser!(u64).range(1..=LARGEST_MAX_RESPONSE_BYTES))]
    pub max_size: u64,
}
