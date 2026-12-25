mod history;
mod import_file;
mod send;
mod vars;
mod write;

use std::io::{self, Write};

use anyhow::{Context, Result, bail, ensure};

use crate::cli::{Cli, Command, ImportArgs, SendOptions};
use crate::code::{self, Language};
use crate::curl;
use crate::display;
use crate::limited_read::read_text;
use crate::session;
use crate::store::{IfExists, MAX_REQUEST_FILE_BYTES, RequestName, RequestStore};
use crate::workspace::Workspace;

pub fn run(cli: Cli) -> Result<()> {
    let workspace = Workspace::open(cli.dir)?;
    let store = workspace.store();
    match cli.command {
        Command::Save(args) => write::save(&store, args),
        Command::Edit(args) => write::edit(&workspace, args),
        Command::List { folder } => list(&store, &folder.unwrap_or_default()),
        Command::Send(args) => send::send(&workspace, &args),
        Command::Run(args) => send::run(&workspace, &args),
        Command::Copy { from, to } => copy(&store, &from, &to),
        Command::Rename { from, to } => rename(&workspace, &from, &to),
        Command::Delete { name } => delete(&workspace, &name),
        Command::Import(args) => import(&store, args),
        Command::ImportFile(args) => import_file::import_file(&workspace, args),
        Command::Export { name, language } => export(&store, &name, language),
        Command::History(args) => history::history(&workspace, args),
        Command::Diff(args) => history::diff(&workspace, &args),
        Command::Vars(args) => vars::vars(&workspace, &args),
        Command::Envs { target } => vars::envs(&workspace, target.as_deref()),
        Command::Forget { session } => forget(&workspace, &session),
        Command::Gui(options) => open_window(workspace, options),
    }
}

fn list(store: &RequestStore, folder: &str) -> Result<()> {
    let folder = folder.trim_end_matches('/');
    let names: Vec<_> = store.names()?.into_iter().filter(|name| name.is_in(folder)).collect();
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

fn copy(store: &RequestStore, from: &str, to: &str) -> Result<()> {
    let (from, to) = (RequestName::parse(from)?, RequestName::parse(to)?);
    let path = store.save(&to, &store.load(&from)?, IfExists::Fail)?;
    writeln!(io::stdout(), "Saved {to} to {}", path.display())?;
    Ok(())
}

fn rename(workspace: &Workspace, from: &str, to: &str) -> Result<()> {
    let (from, to) = (RequestName::parse(from)?, RequestName::parse(to)?);
    let store = workspace.store();
    let path = store.rename(&from, &to, &store.load(&from)?)?;
    keep_going(workspace.history().rename(&from, &to));
    writeln!(io::stdout(), "Saved {to} to {}", path.display())?;
    Ok(())
}

fn forget(workspace: &Workspace, session: &str) -> Result<()> {
    session::forget(&workspace.session_file(session)?)?;
    writeln!(io::stdout(), "Deleted session {session}")?;
    Ok(())
}

fn delete(workspace: &Workspace, name: &str) -> Result<()> {
    let name = RequestName::parse(name)?;
    workspace.store().delete(&name)?;
    keep_going(workspace.history().clear(&name));
    writeln!(io::stdout(), "Deleted {name}")?;
    Ok(())
}

fn import(store: &RequestStore, args: ImportArgs) -> Result<()> {
    let name = RequestName::parse(&args.name)?;
    let command = match args.command {
        Some(command) => command,
        None => read_standard_input()?,
    };
    let imported = curl::import(&command)?;
    let path = store.save(&name, &imported.value, IfExists::from_force(args.force))?;
    print_notes(&imported.notes);
    writeln!(io::stdout(), "Saved {name} to {}", path.display())?;
    Ok(())
}

fn export(store: &RequestStore, name: &str, language: Language) -> Result<()> {
    let exported = code::generate(&store.load(&RequestName::parse(name)?)?, language)?;
    print_notes(&exported.notes);
    writeln!(io::stdout(), "{}", exported.value)?;
    Ok(())
}

#[cfg(feature = "gui")]
fn open_window(workspace: Workspace, options: SendOptions) -> Result<()> {
    crate::gui::run(workspace, options)
}

#[cfg(not(feature = "gui"))]
fn open_window(_: Workspace, _: SendOptions) -> Result<()> {
    bail!(
        "this build has no window; install it with \
         `cargo install --locked --features gui --path .` in the project folder"
    )
}

fn read_standard_input() -> Result<String> {
    read_text(io::stdin().lock(), MAX_REQUEST_FILE_BYTES).context("cannot read standard input")
}

fn print_notes(notes: &[String]) {
    notes.iter().for_each(|note| print_note(&format!("note: {note}")));
}

/// The history is only a help, so a problem with it must not fail the command itself.
fn keep_going(result: Result<()>) {
    if let Err(error) = result {
        print_note(&format!("note: {error:#}"));
    }
}

/// The names behind a request, a folder or nothing at all, in the order in which they run.
fn names_behind(store: &RequestStore, target: Option<&str>) -> Result<Vec<RequestName>> {
    let target = target.unwrap_or_default();
    let requests = store.names()?;
    if let Some(name) = requests.into_iter().find(|name| name.as_str() == target) {
        return Ok(vec![name]);
    }
    let names = store.in_run_order(target.trim_end_matches('/'))?;
    ensure!(!names.is_empty(), "no saved request or folder named `{target}`");
    Ok(names)
}

/// A closed stderr must not stop the work or hide its result.
fn print_note(note: &str) {
    let _ = writeln!(io::stderr(), "{note}");
}
