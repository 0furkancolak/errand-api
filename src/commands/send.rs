//! `send` and `run`.

use std::io::{self, IsTerminal, Write};

use anyhow::{Context, Result, bail};

use super::{keep_going, names_behind, print_note};
use crate::cli::{RunArgs, SendArgs, SendOptions};
use crate::display::{self, BodyTarget};
use crate::env_file::Variables;
use crate::history::{Entry, History};
use crate::json_path::JsonPath;
use crate::rule::plain_text;
use crate::runner::{Performed, check_error_status, perform};
use crate::session::{Cookies, Session};
use crate::store::{RequestName, RequestStore};
use crate::transport::Client;
use crate::workspace::Workspace;

/// Everything that the requests of one command share.
struct Sender {
    store: RequestStore,
    client: Client,
    variables: Variables,
    session: Session,
    history: Option<History>,
}

impl Sender {
    fn new(workspace: &Workspace, options: &SendOptions) -> Result<Self> {
        let session_file = options.session.as_deref().map(|name| workspace.session_file(name)).transpose()?;
        let session = Session::open(session_file)?;
        let cookies = (options.cookies() == Cookies::Keep).then(|| session.cookies.clone());
        Ok(Self {
            store: workspace.store(),
            client: Client::new(options.limits(), options.redirects()).with_cookies(cookies),
            variables: workspace.load_variables(options.env.as_deref())?,
            session,
            history: options.keeps_history().then(|| workspace.history()),
        })
    }

    fn send(&mut self, name: &RequestName, request: &crate::request::SavedRequest) -> Result<Performed> {
        let performed = perform(&self.client, &self.session.add_to(self.variables.clone()), request)?;
        self.session.keep(&performed.captured);
        if let Some(history) = &self.history {
            keep_going(history.record(name, Entry::new(&performed.response, &performed.secrets)));
        }
        Ok(performed)
    }
}

pub fn send(workspace: &Workspace, args: &SendArgs) -> Result<()> {
    let name = RequestName::parse(&args.name)?;
    let select = args.select.as_deref().map(JsonPath::parse).transpose()?;
    let mut sender = Sender::new(workspace, &args.options)?;
    let request = sender.store.load(&name)?;
    // Finds a missing variable before anything is printed.
    request.resolve(&sender.session.add_to(sender.variables.clone()))?;

    print_note(&display::request_summary(&request));
    let performed = sender.send(&name, &request)?;
    print_note(&display::response_summary(&performed.response));
    sender.session.save()?;
    if !performed.captured.is_empty() && !sender.session.has_file() {
        print_note("note: captured values are kept only with `--session NAME` or during `run`");
    }

    print_body(&performed.response.body, select.as_ref())?;
    print_note_if_any(&display::rule_lines(&performed.checks, &performed.captured));
    let failed = performed.checks.iter().filter(|check| !check.has_passed()).count();
    if failed > 0 {
        bail!("{failed} of {} check(s) failed", performed.checks.len());
    }
    Ok(())
}

fn print_note_if_any(text: &str) {
    if !text.is_empty() {
        print_note(text.trim_end());
    }
}

fn print_body(body: &[u8], select: Option<&JsonPath>) -> Result<()> {
    let mut stdout = io::stdout().lock();
    let target = if stdout.is_terminal() { BodyTarget::Terminal } else { BodyTarget::Pipe };
    let Some(path) = select else {
        return Ok(display::write_body(&mut stdout, body, target)?);
    };
    let document = serde_json::from_slice(body).ok().context("the response is not JSON")?;
    let value = path.find(&document).with_context(|| format!("nothing at {path} in the response"))?;
    let text = match value {
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => serde_json::to_string_pretty(value)?,
        single => plain_text(single),
    };
    let text = if target == BodyTarget::Terminal { display::escape_controls(&text) } else { text };
    writeln!(stdout, "{text}")?;
    Ok(())
}

pub fn run(workspace: &Workspace, args: &RunArgs) -> Result<()> {
    let mut sender = Sender::new(workspace, &args.options)?;
    let names = names_behind(&sender.store, args.target.as_deref())?;
    let width = names.iter().map(|name| name.as_str().len()).max().unwrap_or_default();
    let mut failed = 0;
    let mut sent = 0;
    for name in &names {
        sent += 1;
        let (passed, report) = run_one(&mut sender, name, width);
        write!(io::stdout(), "{report}")?;
        if !passed {
            failed += 1;
            if args.stop_on_failure {
                break;
            }
        }
    }
    sender.session.save()?;
    let skipped = names.len() - sent;
    let skipped = if skipped > 0 { format!(", {skipped} not sent") } else { String::new() };
    writeln!(io::stdout(), "\n{} passed, {failed} failed{skipped}", sent - failed)?;
    if failed > 0 {
        bail!("{failed} request(s) failed");
    }
    Ok(())
}

/// Whether the request did what is expected of it, and the lines that say so.
fn run_one(sender: &mut Sender, name: &RequestName, width: usize) -> (bool, String) {
    let sent = sender.store.load(name).and_then(|request| {
        let mut performed = sender.send(name, &request)?;
        performed.checks.extend(check_error_status(&request, &performed.response));
        Ok(performed)
    });
    match sent {
        Ok(performed) => {
            let passed = performed.checks.iter().all(|check| check.has_passed());
            let mark = if passed { display::PASSED } else { display::FAILED };
            let status = display::status_line(&performed.response);
            let rules = display::rule_lines(&performed.checks, &performed.captured);
            let rules: String = rules.lines().map(|line| format!("      {line}\n")).collect();
            (passed, format!("{mark}  {:width$}  {status}\n{rules}", name.as_str()))
        }
        Err(error) => {
            let reason = display::escape_controls(&format!("{error:#}"));
            (false, format!("{}  {:width$}  {reason}\n", display::FAILED, name.as_str()))
        }
    }
}
