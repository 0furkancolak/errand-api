//! `vars` and `envs`. Values are never printed, because any of them may be secret.

use std::collections::BTreeMap;
use std::io::{self, Write};

use anyhow::{Result, bail};

use super::{names_behind, print_note};
use crate::cli::VarsArgs;
use crate::env_file::Variables;
use crate::session::Session;
use crate::store::RequestStore;
use crate::workspace::Workspace;

/// A variable with the first request that uses it and the one that captures it before that.
struct Usage {
    name: String,
    used_by: String,
    captured_by: Option<String>,
}

pub fn vars(workspace: &Workspace, args: &VarsArgs) -> Result<()> {
    let usages = usages(&workspace.store(), args.target.as_deref())?;
    let session = args.session.as_deref().map(|name| workspace.session_file(name)).transpose()?;
    let captured = Session::open(session)?.captured;
    let variables = workspace.load_variables(args.env.as_deref())?;

    let width = usages.iter().map(|usage| usage.name.len()).max().unwrap_or_default();
    for usage in &usages {
        let origin = if captured.contains_key(&usage.name) {
            "captured in the session".to_owned()
        } else if variables.get(&usage.name).is_some() {
            "set".to_owned()
        } else if let Some(request) = &usage.captured_by {
            format!("captured by {request}")
        } else {
            format!("MISSING, used by {}", usage.used_by)
        };
        writeln!(io::stdout(), "{:width$}  {origin}", usage.name)?;
    }
    let missing = missing(&usages, &variables, &captured).len();
    if missing > 0 {
        bail!("{missing} variable(s) missing");
    }
    Ok(())
}

pub fn envs(workspace: &Workspace, target: Option<&str>) -> Result<()> {
    let files = workspace.all_env_files();
    if files.is_empty() {
        print_note("No environment files next to the requests");
        return Ok(());
    }
    let usages = usages(&workspace.store(), target)?;
    let mut unreadable = 0;
    for file in files {
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        match Variables::load(&file) {
            Ok(variables) => {
                let missing = missing(&usages, &variables, &BTreeMap::new());
                let remark = if missing.is_empty() {
                    "complete".to_owned()
                } else {
                    format!("lacks {}", missing.join(", "))
                };
                writeln!(io::stdout(), "{name}  {remark}")?;
            }
            Err(error) => {
                unreadable += 1;
                print_note(&format!("error: {error:#}"));
            }
        }
    }
    if unreadable > 0 {
        bail!("{unreadable} environment file(s) could not be read");
    }
    Ok(())
}

fn usages(store: &RequestStore, target: Option<&str>) -> Result<Vec<Usage>> {
    let mut usages: Vec<Usage> = Vec::new();
    let mut captured_by: BTreeMap<String, String> = BTreeMap::new();
    for name in names_behind(store, target)? {
        let request = store.load(&name)?;
        for variable in request.variable_names()? {
            if !usages.iter().any(|usage| usage.name == variable) {
                let captured_by = captured_by.get(&variable).cloned();
                usages.push(Usage { name: variable, used_by: name.to_string(), captured_by });
            }
        }
        for capture in request.capture {
            captured_by.entry(capture.name).or_insert_with(|| name.to_string());
        }
    }
    Ok(usages)
}

fn missing<'u>(
    usages: &'u [Usage],
    variables: &Variables,
    captured: &BTreeMap<String, String>,
) -> Vec<&'u str> {
    let is_missing = |usage: &&Usage| {
        usage.captured_by.is_none()
            && variables.get(&usage.name).is_none()
            && !captured.contains_key(&usage.name)
    };
    usages.iter().filter(is_missing).map(|usage| usage.name.as_str()).collect()
}
