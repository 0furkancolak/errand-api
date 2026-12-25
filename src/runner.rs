//! Sends one request and applies its rules. The command line and the window both use this.

use anyhow::Result;

use crate::env_file::Variables;
use crate::request::SavedRequest;
use crate::rule::{Check, Evidence, Verdict};
use crate::template;
use crate::transport::{Client, Response};

pub struct Performed {
    pub response: Response,
    pub checks: Vec<Check>,
    /// Names and values for the requests that follow.
    pub captured: Vec<(String, String)>,
}

pub fn perform(client: &Client, variables: &Variables, request: &SavedRequest) -> Result<Performed> {
    let response = client.send(request.resolve(variables)?)?;
    let evidence = Evidence::new(response.status, response.timing.total(), &response.headers, &response.body);
    let expand = |text: &str| template::expand(text, |name| variables.get(name));
    let mut checks: Vec<_> =
        request.expect.iter().map(|expectation| expectation.check(&evidence, expand)).collect();
    let mut captured = Vec::new();
    for capture in &request.capture {
        match capture.read(&evidence) {
            Ok(value) => captured.push((capture.name.clone(), value)),
            Err(error) => checks.push(Check {
                rule: format!("capture {}", capture.name),
                verdict: Verdict::Failed(format!("{error:#}")),
            }),
        }
    }
    Ok(Performed { response, checks, captured })
}

/// Running a whole folder is a test, so an error status fails it unless the request says otherwise.
pub fn check_error_status(request: &SavedRequest, response: &Response) -> Option<Check> {
    let is_error = response.status.is_client_error() || response.status.is_server_error();
    let is_expected = request.expect.iter().any(|expectation| expectation.is_about_status());
    (is_error && !is_expected).then(|| Check {
        rule: "status below 400".to_owned(),
        verdict: Verdict::Failed(format!("got {}", response.status.as_u16())),
    })
}
