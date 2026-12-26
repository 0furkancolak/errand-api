use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use clap::{Args, Parser, Subcommand};

use crate::code::Language;
use crate::request::Method;
use crate::session::Cookies;
use crate::transport::{Limits, Redirects};

const WINDOW_COMMAND: &str = "gui";
const NO_HISTORY_VARIABLE: &str = "ERRAND_API_NO_HISTORY";
const DEFAULT_TIMEOUT_SECONDS: u64 = 30;
const MAX_TIMEOUT_SECONDS: u64 = 3600;
const DEFAULT_MAX_RESPONSE_BYTES: u64 = 10 * 1024 * 1024;
const LARGEST_MAX_RESPONSE_BYTES: u64 = 1024 * 1024 * 1024;

/// Save HTTP requests by name and send them later.
#[derive(Parser)]
#[command(version)]
pub struct Cli {
    #[cfg_attr(
        unix,
        doc = "Folder with the saved requests [env: ERRAND_API_DIR] [default: ~/.config/errand-api]"
    )]
    #[cfg_attr(
        windows,
        doc = "Folder with the saved requests [env: ERRAND_API_DIR] [default: %APPDATA%\\errand-api]"
    )]
    #[arg(long, global = true, value_name = "FOLDER")]
    pub dir: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

impl Cli {
    /// Ends the program with a message when the arguments are wrong.
    pub fn read() -> Self {
        let mut arguments: Vec<OsString> = std::env::args_os().collect();
        let has_only_its_name = arguments.len() <= 1;
        if has_only_its_name && is_opened_by_double_click() {
            arguments = vec![env!("CARGO_PKG_NAME").into(), WINDOW_COMMAND.into()];
        }
        Self::parse_from(arguments)
    }
}

#[cfg(unix)]
fn is_opened_by_double_click() -> bool {
    std::env::current_exe().is_ok_and(|program| crate::app_bundle::contains(&program))
}

/// Windows then opens a new console, while a shell shares its own.
#[cfg(windows)]
fn is_opened_by_double_click() -> bool {
    crate::own_console::exists()
}

#[derive(Subcommand)]
pub enum Command {
    /// Save a request under a name
    Save(SaveArgs),
    /// Change parts of a saved request
    Edit(EditArgs),
    /// List the saved requests, or only those in a folder
    List { folder: Option<String> },
    /// Send a saved request and print the response
    Send(SendArgs),
    /// Send every request of a folder in order and check what is expected of the responses
    Run(RunArgs),
    /// Copy a saved request to a new name
    Copy { from: String, to: String },
    /// Give a saved request a new name, which may be in another folder
    Rename { from: String, to: String },
    /// Delete a saved request and its history
    Delete { name: String },
    /// Save a curl command as a request
    Import(ImportArgs),
    /// Save every request of a Postman collection or an OpenAPI 3 file
    ImportFile(ImportFileArgs),
    /// Print a saved request as a curl command or as code
    Export {
        name: String,

        #[arg(long = "as", value_enum, value_name = "LANGUAGE", default_value_t)]
        language: Language,
    },
    /// List the kept responses of a request, newest first
    History(HistoryArgs),
    /// Compare two kept responses, by default the last two of a request
    Diff(DiffArgs),
    /// List the variables that a request or a folder needs, and which of them are missing
    Vars(VarsArgs),
    /// List the environment files, and what each of them lacks for a request or a folder
    Envs { target: Option<String> },
    /// Delete the captured values and cookies of a named session
    Forget { session: String },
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

    /// Remove the body, the form or the GraphQL query
    #[arg(long, conflicts_with_all = ["body", "body_file", "form", "graphql"])]
    pub no_body: bool,

    /// Remove the way to log in
    #[arg(long, conflicts_with = "auth")]
    pub no_auth: bool,

    /// Remove every capture
    #[arg(long, conflicts_with = "capture")]
    pub no_capture: bool,

    /// Remove every expectation
    #[arg(long, conflicts_with = "expect")]
    pub no_expect: bool,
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

    /// GraphQL query, sent as JSON
    #[arg(long, value_name = "QUERY", conflicts_with_all = ["body", "body_file", "form"])]
    pub graphql: Option<String>,

    /// Variables of the GraphQL query as a JSON object
    #[arg(long, value_name = "JSON", requires = "graphql")]
    pub graphql_variables: Option<String>,

    /// Way to log in: "bearer {{token}}", "basic user:{{password}}", "header X-API-Key: {{key}}" or
    /// "query api_key={{key}}"
    #[arg(long)]
    pub auth: Option<String>,

    /// Keep a part of the response as a variable, such as "token = json $.token" or
    /// "next = header Location"; can be repeated, and `edit` replaces all of them
    #[arg(long, value_name = "CAPTURE")]
    pub capture: Vec<String>,

    /// What the response must be, such as "status 2xx", "time < 500", "header X-Id exists" or
    /// "json $.name == Ada"; can be repeated, and `edit` replaces all of them
    #[arg(long, value_name = "EXPECTATION", allow_hyphen_values = true)]
    pub expect: Vec<String>,

    /// Place in the folder for `run`; lower numbers go first
    #[arg(long, value_name = "NUMBER")]
    pub order: Option<u32>,
}

#[derive(Args)]
pub struct RunArgs {
    /// Folder or request; everything when left out
    pub target: Option<String>,

    /// Do not send the rest after the first failure
    #[arg(long)]
    pub stop_on_failure: bool,

    #[command(flatten)]
    pub options: SendOptions,
}

#[derive(Args)]
pub struct ImportFileArgs {
    /// Postman collection (JSON) or OpenAPI 3 description (JSON or YAML)
    pub file: PathBuf,

    /// Folder for the requests; by default it is named after the collection
    #[arg(long, value_name = "FOLDER")]
    pub into: Option<String>,

    /// Replace saved requests that have the same names
    #[arg(long)]
    pub force: bool,
}

#[derive(Args)]
pub struct HistoryArgs {
    #[arg(required_unless_present = "clear")]
    pub name: Option<String>,

    /// Print the kept response with this number, counted from 1
    #[arg(long, value_name = "NUMBER", conflicts_with = "clear")]
    pub show: Option<usize>,

    /// Delete the history of the request, or all history when no name is given
    #[arg(long)]
    pub clear: bool,
}

#[derive(Args)]
pub struct DiffArgs {
    /// A request, or one of its responses such as `users/list@2`
    pub before: String,

    /// Another request or response to compare with
    pub after: Option<String>,
}

#[derive(Args)]
pub struct VarsArgs {
    /// Folder or request; everything when left out
    pub target: Option<String>,

    /// Environment file, as for `send`
    #[arg(short, long, value_name = "FILE")]
    pub env: Option<PathBuf>,

    /// Also look for values captured in this session
    #[arg(long, value_name = "NAME")]
    pub session: Option<String>,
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

    /// Print only this part of a JSON response, such as "$.orders[0].id"
    #[arg(long, value_name = "PATH")]
    pub select: Option<String>,

    #[command(flatten)]
    pub options: SendOptions,
}

#[derive(Args)]
pub struct SendOptions {
    /// File with NAME=value lines, or `staging` for `staging.env` in the request folder
    /// [default: default.env in the request folder, if it exists]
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

    /// Keep the cookies that servers set and send them back until the command ends
    #[arg(long)]
    pub cookies: bool,

    /// Keep captured values and cookies in a file for later commands
    #[arg(long, value_name = "NAME")]
    pub session: Option<String>,

    /// Do not keep the responses [env: ERRAND_API_NO_HISTORY=1]
    #[arg(long)]
    pub no_history: bool,
}

impl SendOptions {
    pub fn limits(&self) -> Limits {
        Limits { timeout: Duration::from_secs(self.timeout), max_response_bytes: self.max_size }
    }

    pub fn redirects(&self) -> Redirects {
        if self.follow { Redirects::Follow } else { Redirects::Show }
    }

    pub fn cookies(&self) -> Cookies {
        if self.cookies || self.session.is_some() { Cookies::Keep } else { Cookies::Ignore }
    }

    pub fn keeps_history(&self) -> bool {
        !self.no_history && std::env::var_os(NO_HISTORY_VARIABLE).is_none_or(|value| value.is_empty())
    }
}
