//! `history` and `diff`.

use std::io::{self, Write};

use anyhow::{Context, Result, ensure};

use super::print_note;
use crate::calendar::format_utc;
use crate::cli::{DiffArgs, HistoryArgs};
use crate::compare::compare;
use crate::display::escape_controls;
use crate::history::{Entry, History};
use crate::store::RequestName;
use crate::workspace::Workspace;

const NUMBER_MARK: char = '@';

pub fn history(workspace: &Workspace, args: HistoryArgs) -> Result<()> {
    let history = workspace.history();
    let name = args.name.as_deref().map(RequestName::parse).transpose()?;
    match (name, args.show) {
        (None, _) => history.clear_all()?,
        (Some(name), _) if args.clear => history.clear(&name)?,
        (Some(name), Some(number)) => return show(&history.entry(&name, number)?),
        (Some(name), None) => return list(&history, &name),
    }
    writeln!(io::stdout(), "Deleted the history")?;
    Ok(())
}

fn list(history: &History, name: &RequestName) -> Result<()> {
    let entries = history.entries(name)?;
    if entries.is_empty() {
        print_note(&format!("`{name}` has no history yet"));
    }
    for (index, entry) in entries.iter().enumerate() {
        writeln!(io::stdout(), "{:>3}  {}", index + 1, summary(entry))?;
    }
    Ok(())
}

fn summary(entry: &Entry) -> String {
    format!("{}  {} ({} ms, {} bytes)", format_utc(entry.at), entry.status, entry.milliseconds, entry.size)
}

fn show(entry: &Entry) -> Result<()> {
    print_note(&format!("< {}", summary(entry)));
    entry.headers.iter().for_each(|line| print_note(&format!("< {line}")));
    match &entry.body {
        Some(body) => writeln!(io::stdout(), "{}", escape_controls(body))?,
        None => print_note("note: the body was not text and was not kept"),
    }
    if entry.is_cut {
        print_note("note: only the start of the body was kept");
    }
    Ok(())
}

pub fn diff(workspace: &Workspace, args: &DiffArgs) -> Result<()> {
    let history = workspace.history();
    let (before, after) = match &args.after {
        Some(after) => (find(&history, &args.before)?, find(&history, after)?),
        None => {
            ensure!(!args.before.contains(NUMBER_MARK), "name a second response to compare with");
            let name = RequestName::parse(&args.before)?;
            let older = history.entry(&name, 2).context("two kept responses are needed")?;
            (older, history.entry(&name, 1)?)
        }
    };
    print_note(&format!("- {}\n+ {}", summary(&before), summary(&after)));
    let differences = compare(&before, &after);
    if differences.is_empty() {
        print_note("no differences");
    }
    for difference in differences {
        let mut out = io::stdout().lock();
        writeln!(out, "{}", escape_controls(&difference.place))?;
        for (mark, value) in [('-', &difference.before), ('+', &difference.after)] {
            if let Some(value) = value {
                writeln!(out, "  {mark} {}", escape_controls(value))?;
            }
        }
    }
    Ok(())
}

/// `users/list` is the newest response, `users/list@2` the one before it.
fn find(history: &History, reference: &str) -> Result<Entry> {
    let (name, number) = match reference.rsplit_once(NUMBER_MARK) {
        Some((name, number)) => (name, number.parse().ok().context("a number is expected after `@`")?),
        None => (reference, 1),
    };
    history.entry(&RequestName::parse(name)?, number)
}
