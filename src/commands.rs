mod write;

use std::io::{self, IsTerminal, Write};

use anyhow::{Context, Result, bail};

use crate::cli::{Cli, Command, ImportArgs, SendArgs, SendOptions};
use crate::curl;
use crate::display::{self, BodyTarget};
use crate::limited_read::read_text;
use crate::store::{IfExists, MAX_REQUEST_FILE_BYTES, RequestName, RequestStore};
use crate::transport::Client;
use crate::workspace::Workspace;

pub fn run(cli: Cli) -> Result<()> {
    let workspace = Workspace::open(cli.dir)?;
    let store = workspace.store();
    match cli.command {
        Command::Save(args) => write::save(&store, args),
        Command::Edit(args) => write::edit(&store, args),
        Command::List => list(&store),
        Command::Send(args) => send(&workspace, &args),
        Command::Delete { name } => delete(&store, &name),
        Command::Import(args) => import(&store, args),
        Command::Export { name } => export(&store, &name),
        Command::Gui(options) => open_window(workspace, options),
    }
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

fn send(workspace: &Workspace, args: &SendArgs) -> Result<()> {
    let options = &args.options;
    let saved = workspace.store().load(&RequestName::parse(&args.name)?)?;
    let request = saved.resolve(&workspace.load_variables(options.env.as_deref())?)?;

    print_note(&display::request_summary(&saved));
    let response = Client::new(options.limits(), options.redirects()).send(request)?;
    print_note(&display::response_summary(&response));

    let mut stdout = io::stdout().lock();
    let target = if stdout.is_terminal() { BodyTarget::Terminal } else { BodyTarget::Pipe };
    display::write_body(&mut stdout, &response.body, target)?;
    Ok(())
}

fn delete(store: &RequestStore, name: &str) -> Result<()> {
    let name = RequestName::parse(name)?;
    store.delete(&name)?;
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

fn export(store: &RequestStore, name: &str) -> Result<()> {
    let exported = curl::export(&store.load(&RequestName::parse(name)?)?);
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

/// A closed stderr must not stop the work or hide its result.
fn print_note(note: &str) {
    let _ = writeln!(io::stderr(), "{note}");
}
