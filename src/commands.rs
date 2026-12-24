use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};

use crate::cli::{Cli, Command, SaveArgs, SendArgs};
use crate::display::{self, BodyTarget};
use crate::env_file::Variables;
use crate::limited_read::read_text;
use crate::request::{Header, Method, SavedRequest};
use crate::store::{IfExists, MAX_REQUEST_FILE_BYTES, RequestName, RequestStore};
use crate::transport::{self, Limits};

const DIR_VARIABLE: &str = "ERRAND_API_DIR";
const DEFAULT_ENV_FILE: &str = "default.env";
const STANDARD_INPUT: &str = "-";

pub fn run(cli: Cli) -> Result<()> {
    let dir = match cli.dir {
        Some(dir) => dir,
        None => dir_from_environment()?,
    };
    let store = RequestStore::new(&dir);
    match cli.command {
        Command::Save(args) => save(&store, args),
        Command::List => list(&store),
        Command::Send(args) => send(&store, &dir, &args),
        Command::Delete { name } => delete(&store, &name),
    }
}

fn dir_from_environment() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os(DIR_VARIABLE) {
        ensure!(!dir.is_empty(), "{DIR_VARIABLE} is empty; set it to a folder or unset it");
        return Ok(dir.into());
    }
    let home = std::env::home_dir().context("home folder not found; pass --dir")?;
    Ok(home.join(".config").join("errand-api"))
}

fn save(store: &RequestStore, args: SaveArgs) -> Result<()> {
    let name = RequestName::parse(&args.name)?;
    let if_exists = if args.force { IfExists::Replace } else { IfExists::Fail };
    let looks_like_curl_file = args.body.as_deref().is_some_and(is_curl_file_syntax);
    let request = build_request(args)?;
    let path = store.save(&name, &request, if_exists)?;
    if looks_like_curl_file {
        print_note("note: the body was saved as written; to save the content of a file, use --body-file");
    }
    writeln!(io::stdout(), "Saved {name} to {}", path.display())?;
    Ok(())
}

/// curl reads `-d @file` from a file, which this program does not.
fn is_curl_file_syntax(body: &str) -> bool {
    body.strip_prefix('@').is_some_and(|path| !path.is_empty())
}

fn build_request(args: SaveArgs) -> Result<SavedRequest> {
    let body = match args.body_file {
        Some(path) => Some(read_body_file(&path)?),
        None => args.body,
    };
    let default_method = if body.is_some() { Method::Post } else { Method::Get };
    let headers = args.headers.into_iter().map(Header::try_from).collect::<Result<_>>()?;
    let method = args.method.unwrap_or(default_method);
    let request = SavedRequest { method, url: args.url, headers, body };
    request.validate()?;
    Ok(request)
}

fn read_body_file(path: &Path) -> Result<String> {
    if path == Path::new(STANDARD_INPUT) {
        return read_text(io::stdin().lock(), MAX_REQUEST_FILE_BYTES).context("cannot read standard input");
    }
    File::open(path)
        .map_err(Into::into)
        .and_then(|file| read_text(file, MAX_REQUEST_FILE_BYTES))
        .with_context(|| format!("cannot read {}", path.display()))
}

fn list(store: &RequestStore) -> Result<()> {
    let names = store.names()?;
    if names.is_empty() {
        print_note("No saved requests");
        return Ok(());
    }

    let width = names.iter().map(|name| name.as_str().len()).max().unwrap_or(0);
    let mut unreadable = 0;
    for name in &names {
        match store.load(name) {
            Ok(request) => writeln!(io::stdout(), "{}", display::list_line(name, width, &request))?,
            Err(error) => {
                unreadable += 1;
                print_note(&format!("error: {error:#}"));
            }
        }
    }
    if unreadable > 0 {
        bail!("{unreadable} saved request(s) could not be read");
    }
    Ok(())
}

fn send(store: &RequestStore, dir: &Path, args: &SendArgs) -> Result<()> {
    let name = RequestName::parse(&args.name)?;
    let saved = store.load(&name)?;
    let variables = load_variables(dir, args.env.as_deref())?;
    let request = saved.resolve(&variables)?;
    let limits = Limits { timeout: Duration::from_secs(args.timeout), max_response_bytes: args.max_size };

    print_note(&display::request_summary(&saved));
    let response = transport::send(request, limits)?;
    print_note(&display::response_summary(&response));

    let mut stdout = io::stdout().lock();
    let target = if stdout.is_terminal() { BodyTarget::Terminal } else { BodyTarget::Pipe };
    display::write_body(&mut stdout, &response.body, target)?;
    Ok(())
}

/// A closed stderr must not stop the work or hide its result.
fn print_note(note: &str) {
    let _ = writeln!(io::stderr(), "{note}");
}

fn load_variables(dir: &Path, chosen: Option<&Path>) -> Result<Variables> {
    if let Some(path) = chosen {
        return Variables::load(path);
    }
    let default = dir.join(DEFAULT_ENV_FILE);
    if default.try_exists().with_context(|| format!("cannot read {}", default.display()))? {
        return Variables::load(&default);
    }
    Ok(Variables::default())
}

fn delete(store: &RequestStore, name: &str) -> Result<()> {
    let name = RequestName::parse(name)?;
    store.delete(&name)?;
    writeln!(io::stdout(), "Deleted {name}")?;
    Ok(())
}
